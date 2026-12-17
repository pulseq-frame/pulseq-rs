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
use std::f64::consts::FRAC_1_SQRT_2;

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
