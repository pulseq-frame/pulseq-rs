#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
//! RF center computation for pre-1.5 files, where the center is not stored
//! in the file. Per the 1.5 spec, `center` is relative to the start of the RF
//! shape and does not include `delay`.
use pulseq_rs::seq::Sequence;

/// Minimal 1.4 sequence: one block with a single RF pulse with a 100 us
/// delay. Shape 1 (magnitude) peaks at index 2, shape 2 is the phase.
/// `time_shape` selects the time shape id of the pulse (0 = default raster).
fn seq_1_4(time_shape: u32, extra_shapes: &str) -> String {
    format!(
        "\
[VERSION]
major 1
minor 4
revision 0

[DEFINITIONS]
AdcRasterTime 1e-07
BlockDurationRaster 1e-05
GradientRasterTime 1e-05
RadiofrequencyRasterTime 1e-06

[BLOCKS]
1 20 1 0 0 0 0 0

[RF]
1 100 1 2 {time_shape} 100 0 0

[SHAPES]

shape_id 1
num_samples 5
0.1
0.5
1
0.5
0.1

shape_id 2
num_samples 5
0
0
0
0
0
{extra_shapes}"
    )
}

fn rf_center(source: &str) -> (f64, f64) {
    let seq = Sequence::from_source(source).unwrap();
    let rf = seq.blocks[0].rf.as_ref().unwrap();
    (rf.delay, rf.center)
}

#[test]
fn pre_1_5_center_excludes_delay() {
    let (delay, center) = rf_center(&seq_1_4(0, ""));
    assert!((delay - 100e-6).abs() < 1e-12, "delay = {delay}");
    // Peak at index 2, default raster samples at tick centers: 2.5 us.
    assert!((center - 2.5e-6).abs() < 1e-12, "center = {center}");
}

#[test]
fn pre_1_5_center_uses_time_shape() {
    let time_shape = "
shape_id 3
num_samples 5
0
1
4
5
6
";
    let (_, center) = rf_center(&seq_1_4(3, time_shape));
    // Peak at index 2, which the time shape places at 4 us.
    assert!((center - 4e-6).abs() < 1e-12, "center = {center}");
}
