use crate::error::{InterpreterError, InterpreterWarning};
use num_complex::Complex64;
use std::collections::HashMap;
use std::f64::consts::TAU;
use std::sync::Arc;

mod convert;
mod math;
mod shift;

pub use math::{Quaternion, Transform};

/// Times `[s]` closer than this are treated as equal. Shape times and delays
/// are raster multiples computed in floating point, so the same instant can
/// arrive with slightly different bits from different events.
const TIME_EPS: f64 = 1e-12;

#[derive(Debug, Clone)]
pub struct Sequence {
    pub name: Option<String>,
    /// Per-axis FOV `[m]` - based on [1, 1, 1] if .seq file did not define FOV
    pub fov: [f64; 3],
    pub blocks: Vec<Block>,
}

impl Sequence {
    /// Parameters:
    /// - `fov`: scale, rotation and position of the FOV. The scale must be
    ///   positive and the rotation a unit quaternion.
    /// - `larmor`: Larmor frequency `[Hz]` - used for relative freq/phase.
    /// - `soft_delays`: values for soft delays, keyed by their hint string.
    pub fn from_seq(
        seq: &crate::seq::Sequence,
        fov: Transform,
        larmor: f64,
        soft_delays: HashMap<String, f64>,
    ) -> Result<(Self, Vec<InterpreterWarning>), InterpreterError> {
        if !fov.validate() {
            return Err(InterpreterError::NonUnitaryFov);
        }

        let mut warnings = Vec::new();
        let seq = convert::convert(seq, fov, larmor, soft_delays, &mut warnings)?;
        Ok((seq, warnings))
    }

    /// Start time `[s]` of every block since the start of the sequence.
    pub fn block_starts(&self) -> impl Iterator<Item = f64> {
        self.blocks.iter().scan(0.0, |time, block| {
            let start = *time;
            *time += block.duration;
            Some(start)
        })
    }
}

#[derive(Debug, Clone)]
pub struct Block {
    /// `[s]`
    pub duration: f64,
    pub rf: Option<Rf>,
    pub gx: Option<Gradient>,
    pub gy: Option<Gradient>,
    pub gz: Option<Gradient>,
    pub adc: Option<Adc>,
    /// Triggers from the `triggers` extension active in this block.
    pub triggers: Vec<Trigger>,
    /// Label state from the `labelset` / `labelinc` extension.
    pub labels: BlockLabels,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BlockLabels {
    /// Repetition gating from the `ONCE` label.
    pub once: Once,
    /// `PMC` label - block can be prospectively motion-corrected.
    pub pmc: bool,
    /// `TRID` counter - marks the start (and identity) of a repeated seq part
    pub trid: i32,
}

/// tells if block should be measured only in the first or last repetition
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Once {
    #[default]
    Always = 0,
    First = 1,
    Last = 2,
}

#[derive(Debug, Clone)]
pub struct Trigger {
    pub typ: u32,
    pub channel: u32,
    /// `[s]`
    pub delay: f64,
    /// `[s]`
    pub duration: f64,
}

#[derive(Debug, Clone)]
pub struct Rf {
    /// `[Hz]`
    pub amp: f64,
    /// `[rad]` - relative and offset components combined via the larmor
    /// frequency, plus the phase due to the FOV position.
    pub phase: f64,
    /// `[s]`
    pub delay: f64,
    /// `[s]` - relative to the start of the shape, does not include `delay`
    pub center: f64,
    /// `[Hz]` - relative and offset components combined via the larmor
    /// frequency, plus the offset due to the FOV position. Its phase is zero at
    /// the start of the shape.
    pub freq: f64,
    /// Combined amplitude × exp(i × phase) base shape. Contains the phase
    /// modulation needed to shift the FOV if the gradients are not constant.
    pub shape: Arc<Shape<Complex64>>,
    /// Per-channel shim weights, one complex value per transmit channel.
    /// Sourced from either the official `rf_shims` extension on the block or
    /// the pTx (Martin) shim shape attached to the seq RF.
    /// A missing shim is represented as `vec![Complex64::new(1.0, 0.0)]`.
    pub shims: Vec<Complex64>,
    /// forwarded from raw sequence - specifies what purpose this pulse has.
    pub rf_use: crate::raw::RfUse,
}

/// Remove type distinction - Trap gradients are converted to Free with time shape
#[derive(Debug, Clone)]
pub struct Gradient {
    /// `[Hz/m]` - already FOV-scaled and rotated.
    pub amp: f64,
    /// `[s]`
    pub delay: f64,
    pub shape: Arc<Shape<f64>>,
}

impl Gradient {
    /// `[Hz/m]` at `time` since the start of the block, 0 outside of the shape.
    pub fn value_at(&self, time: f64) -> f64 {
        let local = time - self.delay;
        if local < -TIME_EPS || local > self.shape.duration + TIME_EPS {
            0.0
        } else {
            self.amp * self.shape.interpolate(local)
        }
    }

    /// `[1/m]` integral from `t0` to `t1`, both since the start of the block.
    pub fn moment(&self, t0: f64, t1: f64) -> f64 {
        self.amp * self.shape.integral(t0 - self.delay, t1 - self.delay)
    }
}

#[derive(Debug, Clone)]
pub struct Adc {
    pub num: u32,
    /// `[s]`
    pub dwell: f64,
    /// `[s]`
    pub delay: f64,
    /// `[Hz]` - relative and offset components combined via the larmor
    /// frequency, plus the offset due to the FOV position. Its phase is zero at
    /// `delay`, half a dwell time before the first sample.
    pub freq: f64,
    /// `[rad]` - relative and offset components combined via the larmor
    /// frequency, plus the phase due to the FOV position.
    pub phase: f64,
    /// Optional per-sample phase modulation `[rad]`, applied on top of `phase`
    /// and `freq`. Contains the modulation needed to shift the FOV if the
    /// gradients are not constant.
    pub phase_shape: Option<Arc<Shape<f64>>>,
    /// Snapshot of the label state at the time this ADC fires.
    pub labels: Labels,
}

impl Adc {
    /// Time `[s]` of every sample since the start of the block. Samples are in
    /// the center of their dwell time.
    pub fn sample_times(&self) -> impl Iterator<Item = f64> {
        (0..self.num).map(|n| self.delay + (n as f64 + 0.5) * self.dwell)
    }

    /// Phase `[rad]` of the receiver at every sample, combined from `phase`,
    /// `freq` and `phase_shape`. Subtract it from the phase of the signal to
    /// demodulate it.
    pub fn sample_phases(&self) -> impl Iterator<Item = f64> {
        self.sample_times().map(|time| {
            let local = time - self.delay;
            let shape = self.phase_shape.as_ref();
            let modulation = shape.map_or(0.0, |shape| shape.interpolate(local));
            self.phase + TAU * self.freq * local + modulation
        })
    }
}

/// Per-ADC label state. Counters reflect the running value at this ADC,
/// boolean flags are sticky until cleared by another `LABELSET`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Labels {
    pub slc: i32,
    pub seg: i32,
    pub rep: i32,
    pub avg: i32,
    pub set: i32,
    pub eco: i32,
    pub phs: i32,
    pub lin: i32,
    pub par: i32,
    pub acq: i32,
    pub nav: bool,
    pub rev: bool,
    pub sms: bool,
    pub ref_: bool,
    pub ima: bool,
    pub off: bool,
    pub noise: bool,
}

/// Sparse sample representation, mirroring `seq::Shape` but with `time` and
/// `duration` in seconds (already multiplied by the appropriate raster during
/// seq→int lowering). `int` no longer carries a `time_raster`, since every
/// shape already knows its own absolute timing.
///
/// Invariants: same as `seq::Shape`. `duration` is the total active extent in
/// seconds and may be larger than `*time.last()` (e.g. for shapes with samples
/// at centers `[0.5, 1.5, …, N-0.5] * raster`, duration is `N * raster`).
#[derive(Debug, Clone)]
pub struct Shape<T> {
    /// Absolute times in seconds for each sample.
    pub time: Vec<f64>,
    /// Sample values aligned with `time` 1:1.
    pub amp: Vec<T>,
    /// Total active extent in seconds. Not necessarily `*time.last()`.
    pub duration: f64,
}

impl<T> Shape<T> {
    /// Validate invariants. Mirrors `seq::Shape::new` but with `f64` time and
    /// duration.
    pub fn new(time: Vec<f64>, amp: Vec<T>, duration: f64) -> Option<Self> {
        if time.len() != amp.len() || time.is_empty() {
            return None;
        }
        if !time.array_windows().all(|[w1, w2]| w1 < w2) {
            return None;
        }
        if time.iter().any(|&t| t < 0.0 || t > duration) {
            return None;
        }
        Some(Self {
            time,
            amp,
            duration,
        })
    }
}

impl<T> Shape<T>
where
    T: Copy
        + std::ops::Add<Output = T>
        + std::ops::Sub<Output = T>
        + std::ops::Mul<f64, Output = T>,
{
    /// Linear interpolation at `time` (in seconds). Returns `amp[0]` for
    /// `time <= time[0]` and `*amp.last()` for `time >= time.last()`.
    #[allow(clippy::indexing_slicing)]
    pub fn interpolate(&self, time: f64) -> T {
        if time <= self.time[0] {
            return self.amp[0];
        }
        let last = self.time.len() - 1;
        if time >= self.time[last] {
            return self.amp[last];
        }
        let idx = self.time.partition_point(|&t| t < time);
        let t0 = self.time[idx - 1];
        let t1 = self.time[idx];
        let frac = (time - t0) / (t1 - t0);
        self.amp[idx - 1] + (self.amp[idx] - self.amp[idx - 1]) * frac
    }

    /// Exact integral of the linearly interpolated shape from `t0` to `t1`.
    /// The shape is zero outside of `0..duration`.
    #[allow(clippy::indexing_slicing)]
    pub fn integral(&self, t0: f64, t1: f64) -> T
    where
        T: std::iter::Sum,
    {
        if t1 < t0 {
            return self.integral(t1, t0) * -1.0;
        }
        let t0 = t0.max(0.0).min(self.duration);
        let t1 = t1.max(0.0).min(self.duration);
        // All samples in t0..=t1
        let start = self.time.partition_point(|&t| t < t0);
        let end = self.time.partition_point(|&t| t <= t1);

        let mut last = (t0, self.interpolate(t0));
        (start..end)
            .map(|i| (self.time[i], self.amp[i]))
            .chain([(t1, self.interpolate(t1))])
            .map(|(time, amp)| {
                let area = (last.1 + amp) * (0.5 * (time - last.0));
                last = (time, amp);
                area
            })
            .sum()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn assert_close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-12, "{a} != {b}");
    }

    /// Rises from 0 to 1 until t = 1, constant until t = 3
    fn ramp() -> Shape<f64> {
        Shape::new(vec![0.0, 1.0, 2.0], vec![0.0, 1.0, 1.0], 3.0).unwrap()
    }

    #[test]
    fn shape_integral() {
        assert_close(ramp().integral(0.0, 3.0), 2.5);
        assert_close(ramp().integral(0.5, 1.5), 0.375 + 0.5);
        // Between two samples
        assert_close(ramp().integral(0.2, 0.4), 0.06);
        // Zero outside of the shape
        assert_close(ramp().integral(-5.0, 10.0), 2.5);
        assert_close(ramp().integral(4.0, 5.0), 0.0);
        // Swapped limits
        assert_close(ramp().integral(3.0, 0.0), -2.5);
    }

    #[test]
    fn gradient_in_block_time() {
        let grad = Gradient {
            amp: -2.0,
            delay: 10.0,
            shape: Arc::new(ramp()),
        };
        assert_close(grad.value_at(9.9), 0.0);
        assert_close(grad.value_at(10.5), -1.0);
        assert_close(grad.value_at(13.0), -2.0);
        assert_close(grad.value_at(13.1), 0.0);
        assert_close(grad.moment(0.0, 11.0), -1.0);
        assert_close(grad.moment(11.0, 20.0), -4.0);
    }

    #[test]
    fn adc_samples() {
        let modulation = Shape::new(vec![0.5, 1.5], vec![0.0, 0.2], 2.0).unwrap();
        let adc = Adc {
            num: 2,
            dwell: 1.0,
            delay: 10.0,
            freq: 0.25,
            phase: 0.1,
            phase_shape: Some(Arc::new(modulation)),
            labels: Labels::default(),
        };
        let times: Vec<f64> = adc.sample_times().collect();
        assert_eq!(times, [10.5, 11.5]);
        let phases: Vec<f64> = adc.sample_phases().collect();
        assert_eq!(phases.len(), 2);
        for (phase, expected) in phases.iter().zip([0.1 + TAU * 0.125, 0.3 + TAU * 0.375]) {
            assert_close(*phase, expected);
        }
    }

    #[test]
    fn block_starts_add_up_durations() {
        let block = |duration| Block {
            duration,
            rf: None,
            gx: None,
            gy: None,
            gz: None,
            adc: None,
            triggers: Vec::new(),
            labels: BlockLabels::default(),
        };
        let seq = Sequence {
            name: None,
            fov: [1.0; 3],
            blocks: vec![block(1.0), block(0.5), block(2.0)],
        };
        assert_eq!(seq.block_starts().collect::<Vec<_>>(), [0.0, 1.0, 1.5]);
    }
}
