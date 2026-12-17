use std::f64::consts::TAU;
use std::sync::Arc;

use num_complex::Complex64;

use super::{Adc, Gradient, Rf, Shape, TIME_EPS};

/// Moves the FOV by changing the frequency and phase of RF pulses and ADCs.
///
/// With the gradients `G(t)`, spins at `position` precess faster than those in
/// the isocenter by the frequency `G(t) * position`. RF pulses and ADCs that
/// follow this frequency act on `position` exactly as they acted on the
/// isocenter before. Their phase has to follow as well: it is increased by the
/// integral of the frequency since the start of the sequence.
pub struct FovShift {
    /// `[m]`
    position: [f64; 3],
    /// Phase `[cycles]` at the start of the current block, only the fractional
    /// part is stored
    cycles: f64,
}

impl FovShift {
    pub fn new(position: [f64; 3]) -> Self {
        Self {
            position,
            cycles: 0.0,
        }
    }

    /// Shifts the events of a block with the given (transformed) `grads`.
    pub fn apply(
        &self,
        grads: [Option<&Gradient>; 3],
        rf: Option<&mut Rf>,
        adc: Option<&mut Adc>,
        rf_raster: f64,
    ) {
        if self.position == [0.0; 3] {
            return;
        }
        let offset = FreqOffset::new(self.position, grads);
        if let Some(rf) = rf {
            self.shift_rf(&offset, rf, rf_raster);
        }
        if let Some(adc) = adc {
            self.shift_adc(&offset, adc);
        }
    }

    /// Moves on to the next block. Must be called for every block, even if its
    /// events are not shifted.
    pub fn advance(&mut self, grads: [Option<&Gradient>; 3], duration: f64) {
        let offset = FreqOffset::new(self.position, grads);
        self.cycles = (self.cycles + offset.cycles(0.0, duration)).fract();
    }

    fn shift_rf(&self, offset: &FreqOffset, rf: &mut Rf, raster: f64) {
        let (Some(first), Some(last)) = (rf.shape.time.first(), rf.shape.time.last()) else {
            return;
        };
        let (mut start, mut end) = (rf.delay + first, rf.delay + last);
        if !offset.is_constant(start, end) {
            // Old pypulseq versions append the ringdown time to the shape as
            // zeros, which overlap with the gradient ramp and can be ignored
            let (first, last) = active_range(&rf.shape, raster);
            (start, end) = (rf.delay + first, rf.delay + last);
        }
        let center = (rf.delay + rf.center).clamp(start, end);

        let (freq, phase) = self.freq_and_phase(offset, rf.delay, center);
        rf.freq += freq;
        rf.phase += phase;

        if !offset.is_constant(start, end) {
            // Custom time shapes can be too coarse for the phase modulation
            let time = with_raster(&rf.shape, raster);
            let residual = offset.residual_phase(rf.delay, &time, center);
            let amp = time
                .iter()
                .zip(residual)
                .map(|(&t, phase)| rf.shape.interpolate(t) * Complex64::cis(phase))
                .collect();
            rf.shape = Arc::new(Shape {
                time,
                amp,
                duration: rf.shape.duration,
            });
        }
    }

    fn shift_adc(&self, offset: &FreqOffset, adc: &mut Adc) {
        let time: Vec<f64> = (0..adc.num).map(|n| (n as f64 + 0.5) * adc.dwell).collect();
        let (Some(first), Some(last)) = (time.first(), time.last()) else {
            return;
        };
        let (start, end) = (adc.delay + first, adc.delay + last);
        let center = 0.5 * (start + end);

        let (freq, phase) = self.freq_and_phase(offset, adc.delay, center);
        adc.freq += freq;
        adc.phase += phase;

        if !offset.is_constant(start, end) {
            let mut amp = offset.residual_phase(adc.delay, &time, center);
            if let Some(shape) = &adc.phase_shape {
                for (phase, &t) in amp.iter_mut().zip(&time) {
                    *phase += shape.interpolate(t);
                }
            }
            adc.phase_shape = Some(Arc::new(Shape {
                time,
                amp,
                duration: adc.num as f64 * adc.dwell,
            }));
        }
    }

    /// Frequency `[Hz]` and phase `[rad]` to add to an event that starts at
    /// `delay`, so that both are correct at the block time `center`.
    fn freq_and_phase(&self, offset: &FreqOffset, delay: f64, center: f64) -> (f64, f64) {
        let freq = offset.freq(center);
        let cycles = self.cycles + offset.cycles(0.0, center) - freq * (center - delay);
        (freq, TAU * cycles.fract())
    }
}

/// Frequency offset at the FOV position during a block. All times are `[s]`
/// since the start of the block.
struct FreqOffset<'a> {
    /// Gradients with the position along their axis
    grads: Vec<(f64, &'a Gradient)>,
}

impl<'a> FreqOffset<'a> {
    fn new(position: [f64; 3], grads: [Option<&'a Gradient>; 3]) -> Self {
        let grads = position
            .into_iter()
            .zip(grads)
            .filter_map(|(pos, grad)| Some((pos, grad?)))
            .filter(|(pos, _)| *pos != 0.0)
            .collect();
        Self { grads }
    }

    /// `[Hz]`
    fn freq(&self, time: f64) -> f64 {
        self.grads.iter().map(|(p, g)| p * g.value_at(time)).sum()
    }

    /// Integral of the frequency from `t0` to `t1`
    fn cycles(&self, t0: f64, t1: f64) -> f64 {
        self.grads.iter().map(|(p, g)| p * g.moment(t0, t1)).sum()
    }

    /// The frequency is linear between the points of the gradient shapes, so
    /// it is enough to compare it at those and at the start and end.
    fn is_constant(&self, start: f64, end: f64) -> bool {
        let peak: f64 = self.grads.iter().map(|(p, g)| (p * g.amp).abs()).sum();
        let expected = self.freq(start);
        self.grads
            .iter()
            .flat_map(|(_, g)| {
                let edges = [0.0, g.shape.duration];
                edges
                    .into_iter()
                    .chain(g.shape.time.iter().copied())
                    .map(|t| g.delay + t)
            })
            .filter(|t| (start..end).contains(t))
            .chain([end])
            .all(|t| (self.freq(t) - expected).abs() <= 1e-6 * peak)
    }

    /// Phase `[rad]` at the sorted times `delay + time`, which is left over
    /// after applying the phase and the constant frequency at `center`.
    fn residual_phase(&self, delay: f64, time: &[f64], center: f64) -> Vec<f64> {
        let freq = self.freq(center);
        let mut last = center;
        let mut cycles = 0.0;
        time.iter()
            .map(|t| {
                let t = delay + t;
                cycles += self.cycles(last, t);
                last = t;
                TAU * (cycles - freq * (t - center))
            })
            .collect()
    }
}

/// Times of the shape, filled up with the samples of the default `raster`
fn with_raster(shape: &Shape<Complex64>, raster: f64) -> Vec<f64> {
    let (Some(&first), Some(&last)) = (shape.time.first(), shape.time.last()) else {
        return Vec::new();
    };
    let mut time: Vec<f64> = (0..)
        .map(|i| (i as f64 + 0.5) * raster)
        .skip_while(|&t| t <= first)
        .take_while(|&t| t < last)
        .chain(shape.time.iter().copied())
        .collect();
    time.sort_by(f64::total_cmp);
    time.dedup_by(|b, a| *b - *a <= TIME_EPS);
    time
}

/// First and last time at which the shape is not zero
fn active_range(shape: &Shape<Complex64>, raster: f64) -> (f64, f64) {
    let peak = shape.amp.iter().map(|a| a.norm()).fold(0.0, f64::max);
    let mut active = with_raster(shape, raster)
        .into_iter()
        .filter(|&t| shape.interpolate(t).norm() > 1e-6 * peak);
    let first = active.next().unwrap_or(0.0);
    let last = active.next_back().unwrap_or(first);
    (first, last)
}
