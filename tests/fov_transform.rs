#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
//! Applies FOV transforms to small sequences where the expected result is
//! known, without using the transformation code of the crate itself.
use std::collections::HashMap;
use std::f64::consts::{FRAC_1_SQRT_2, TAU};

use num_complex::Complex64;
use pulseq::int::{self, Block, Gradient, Quaternion, Transform};
use pulseq::seq;

/// One block with a trapezoid of 1000 Hz/m on x, using extension list `ext`:
/// 0 = nothing, 1 = rotate by +90° about z (x -> y), 2 = NOROT, 3 = both
fn gx_seq(ext: u32) -> String {
    format!(
        "\
[VERSION]
major 1
minor 5
revision 1

[DEFINITIONS]
AdcRasterTime 1e-07
BlockDurationRaster 1e-05
GradientRasterTime 1e-05
RadiofrequencyRasterTime 1e-06

[BLOCKS]
1 100 0 1 0 0 0 {ext}

[TRAP]
1 1000 100 800 100 0

[EXTENSIONS]
1 1 1 0
2 2 1 0
3 1 1 2

extension ROTATIONS 1
1 0.7071067811865476 0 0 0.7071067811865476

extension LABELSET 2
1 1 NOROT
"
    )
}

/// 90° rotation about x: y -> z
const Y_TO_Z: Quaternion = Quaternion([FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0, 0.0]);
/// 90° rotation about z: x -> y
const X_TO_Y: Quaternion = Quaternion([FRAC_1_SQRT_2, 0.0, 0.0, FRAC_1_SQRT_2]);

fn interpret(source: &str, fov: Transform) -> Vec<Block> {
    let seq = seq::Sequence::from_source(source).unwrap();
    let (seq, warnings) = int::Sequence::from_seq(&seq, fov, 0.0, HashMap::new()).unwrap();
    assert!(warnings.is_empty());
    seq.blocks
}

fn rotated(rotation: Quaternion) -> Transform {
    Transform {
        rotation,
        ..Default::default()
    }
}

fn assert_grad_amps(source: &str, fov: Transform, expected: [f64; 3]) {
    let block = &interpret(source, fov)[0];
    let amp = |g: &Option<Gradient>| g.as_ref().map_or(0.0, |g| g.amp);
    let amps = [amp(&block.gx), amp(&block.gy), amp(&block.gz)];
    for (a, b) in amps.iter().zip(expected) {
        assert!((a - b).abs() < 1e-9, "{amps:?} != {expected:?}");
    }
}

#[test]
fn gradients_rotate_with_the_fov() {
    assert_grad_amps(&gx_seq(0), rotated(X_TO_Y), [0.0, 1000.0, 0.0]);
    assert_grad_amps(&gx_seq(0), rotated(Y_TO_Z), [1000.0, 0.0, 0.0]);
}

#[test]
fn rotation_extension_rotates_gradients() {
    assert_grad_amps(&gx_seq(1), Transform::default(), [0.0, 1000.0, 0.0]);
}

#[test]
fn rotation_extension_is_applied_before_the_fov() {
    assert_grad_amps(&gx_seq(1), rotated(Y_TO_Z), [0.0, 0.0, 1000.0]);
}

#[test]
fn norot_ignores_the_fov_but_not_the_extension() {
    assert_grad_amps(&gx_seq(2), rotated(X_TO_Y), [1000.0, 0.0, 0.0]);
    assert_grad_amps(&gx_seq(3), rotated(Y_TO_Z), [0.0, 1000.0, 0.0]);
}

/// RF pulses and ADCs during constant and changing gradients, some of them
/// with NOPOS. All times are multiples of 10 us.
const SHIFT_SEQ: &str = "\
[VERSION]
major 1
minor 5
revision 1

[DEFINITIONS]
AdcRasterTime 1e-07
BlockDurationRaster 1e-05
GradientRasterTime 1e-05
RadiofrequencyRasterTime 1e-06

# 1: RF, constant gradient         4: ADC, constant gradient
# 2: RF, changing gradients        5: ADC, changing gradients
# 3: RF, changing gradient, NOPOS  6: RF with a coarse shape on a ramp
# 7: RF on the flat top, followed by zeros on the ramp
[BLOCKS]
1 100 1 0 0 1 0 0
2 100 1 2 3 1 0 0
3 100 1 0 3 0 0 1
4 100 0 2 0 0 1 2
5 120 0 2 3 1 2 0
6 100 2 0 0 2 0 0
7 100 3 0 0 1 0 0

[RF]
1 100 1 2 0 4 200 0 0 500 0.3 e
2 100 3 4 5 50 100 0 0 0 0 r
3 100 7 8 9 50 800 0 0 0 0 e

[TRAP]
1  400000 100 800 100 0
2 -300000 200 400 200 100
3  250000 300   0 300 150

[ADC]
1  8 50000 300 0 0 100 0.5 0
2 10 80000 100 0 0 100 0.5 6

[EXTENSIONS]
1 1 1 0
2 1 2 0

extension LABELSET 1
1 1 NOPOS
2 0 NOPOS

[SHAPES]

shape_id 1
num_samples 8
0.1
0.4
0.7
1
0.9
0.6
0.3
0.2

shape_id 2
num_samples 8
0
0
0
0
0.1
0.1
0.1
0.1

shape_id 3
num_samples 2
1
1

shape_id 4
num_samples 2
0
0

shape_id 5
num_samples 2
0
100

shape_id 6
num_samples 10
0
0.1
0.2
0.3
0.4
0.5
0.4
0.3
0.2
0.1

shape_id 7
num_samples 4
1
1
0
0

shape_id 8
num_samples 4
0
0
0
0

shape_id 9
num_samples 4
0
99
100
150
";

const POSITION: [f64; 3] = [0.03, -0.05, 0.08];

/// Phase `[cycles]` at `POSITION` since the start of the sequence. Sums up the
/// gradients in steps of 0.5 us, which is exact: all corners are multiples.
fn cycles_at(blocks: &[Block], block: usize, time: f64) -> f64 {
    const STEP: f64 = 0.5e-6;
    let freq = |block: &Block, t: f64| -> f64 {
        [&block.gx, &block.gy, &block.gz]
            .iter()
            .zip(POSITION)
            .map(|(g, pos)| {
                let Some(g) = g else { return 0.0 };
                let local = t - g.delay;
                if local < 0.0 || local > g.shape.duration {
                    return 0.0;
                }
                pos * g.amp * g.shape.interpolate(local)
            })
            .sum()
    };
    let integrate = |block: &Block, end: f64| -> f64 {
        let steps = (end / STEP).round() as usize;
        (0..steps)
            .map(|i| freq(block, (i as f64 + 0.5) * STEP) * STEP)
            .sum()
    };
    let before: f64 = blocks[..block]
        .iter()
        .map(|b| integrate(b, b.duration))
        .sum();
    before + integrate(&blocks[block], time)
}

/// Signal of the RF pulse, `t` is relative to the start of its shape
fn rf_signal(rf: &int::Rf, t: f64) -> Complex64 {
    rf.shape.interpolate(t) * Complex64::cis(TAU * rf.freq * t + rf.phase)
}

/// Phase of the ADC, `t` is relative to its start
fn adc_signal(adc: &int::Adc, t: f64) -> Complex64 {
    let shape = adc.phase_shape.as_ref().map_or(0.0, |s| s.interpolate(t));
    Complex64::cis(TAU * adc.freq * t + adc.phase + shape)
}

/// Compares the shifted sequence to one with the same gradients but without
/// the shift: RF and ADC must follow the phase of the spins at `POSITION`.
fn check_shift(scale: f64, rotation: Quaternion) {
    let fov = |position| Transform {
        scale,
        rotation,
        position,
    };
    let before = interpret(SHIFT_SEQ, fov([0.0; 3]));
    let after = interpret(SHIFT_SEQ, fov(POSITION));

    for i in 0..before.len() {
        let nopos = i == 2;
        let spins = |t: f64| {
            let cycles = if nopos { 0.0 } else { cycles_at(&before, i, t) };
            Complex64::cis(TAU * cycles)
        };
        if let (Some(a), Some(b)) = (&before[i].rf, &after[i].rf) {
            let count = (a.shape.duration / 1e-6).round() as usize;
            for n in 0..count {
                let t = (n as f64 + 0.5) * 1e-6;
                let expected = rf_signal(a, t) * spins(a.delay + t);
                let error = (rf_signal(b, t) - expected).norm();
                assert!(error < 1e-6, "RF in block {}, {t}: {error}", i + 1);
            }
        }
        if let (Some(a), Some(b)) = (&before[i].adc, &after[i].adc) {
            for n in 0..a.num {
                let t = (n as f64 + 0.5) * a.dwell;
                let expected = adc_signal(a, t) * spins(a.delay + t);
                let error = (adc_signal(b, t) - expected).norm();
                assert!(error < 1e-6, "ADC in block {}, {t}: {error}", i + 1);
            }
        }
    }
}

#[test]
fn shift_follows_the_phase_of_the_spins() {
    check_shift(1.0, Quaternion::default());
    check_shift(1.5, Quaternion::default());
    // Not a multiple of 90°, so all axes are mixed
    check_shift(0.7, Quaternion([0.5, 0.1, -0.7, 0.5]));
}

#[test]
fn constant_gradients_only_need_an_offset() {
    let fov = Transform {
        position: POSITION,
        ..Default::default()
    };
    let before = interpret(SHIFT_SEQ, Transform::default());
    let after = interpret(SHIFT_SEQ, fov);

    // Slice selection on z: 400 kHz/m * 0.08 m
    let rf = after[0].rf.as_ref().unwrap();
    assert!((rf.freq - (500.0 + 32e3)).abs() < 1e-6, "{}", rf.freq);
    assert_eq!(rf.shape.amp, before[0].rf.as_ref().unwrap().shape.amp);
    let rf = after[6].rf.as_ref().unwrap();
    assert_eq!(rf.shape.amp, before[6].rf.as_ref().unwrap().shape.amp);
    // Readout on x: -300 kHz/m * 0.03 m
    let adc = after[3].adc.as_ref().unwrap();
    assert!((adc.freq - (100.0 - 9e3)).abs() < 1e-6, "{}", adc.freq);
    assert!(adc.phase_shape.is_none());
}

#[test]
fn nopos_keeps_the_events() {
    let fov = Transform {
        position: POSITION,
        ..Default::default()
    };
    let rf = |blocks: Vec<Block>| {
        let rf = blocks[2].rf.as_ref().unwrap();
        (rf.freq, rf.phase, rf.shape.amp.clone())
    };
    let before = rf(interpret(SHIFT_SEQ, Transform::default()));
    assert_eq!(before, rf(interpret(SHIFT_SEQ, fov)));
}
