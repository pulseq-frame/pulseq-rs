use std::fmt::Display;

use crate::error;

pub mod helpers;
mod pulseq_1_2;
mod pulseq_1_3;
mod pulseq_1_4;
mod pulseq_1_5;

// Pulseq is parsed into the following structs, which are modelled after the
// newest supported pulseq version. Older versions need to convert the data.
// This way, other code doesn't need to deal with version differences.

// Pulseq file format changes:
// v1.2: * Earliest tagged version on git and that we support
// v1.3: * Introduced extensions - Blocks are extended by one additional ID
// v1.4: * Removed Delay events - second value in Block changed from a delay ID
//         to the duration of the Block (in multiples of the block_dur_raster)
//       * Rf and Gradient now have an optional time_id for time shapes
//       * Also added mandatory definitions. Spec defines FOV units to be meters
//       * Shapes can be compressed
// vPtx: * Rf extended by two shape IDs for mag and phase shim arrays.
//         This is allowed in all pulseq versions.
//         https://gitlab.cs.fau.de/mrzero/pypulseq_rfshim

pub fn parse_file(source: &str) -> Result<Vec<Section>, error::ParseError> {
    // parse file twice, first time to only see version, second time below for full parse
    use winnow::combinator::{opt, preceded};
    use winnow::prelude::*;
    let mut tmp = source;
    let version = preceded(opt(helpers::nl), pulseq_1_2::version).parse_next(&mut tmp)?;

    // let version = (helpers::nl().opt() + pulseq_1_2::version() + ezpc::none_of("").repeat(0..))
    //     .parse_all(source)?;

    match version {
        Version {
            major: 1, minor: 2, ..
        } => Ok(pulseq_1_2::file.parse(source)?),
        Version {
            major: 1, minor: 3, ..
        } => Ok(pulseq_1_3::file.parse(source)?),
        Version {
            major: 1, minor: 4, ..
        } => Ok(pulseq_1_4::file.parse(source)?),
        Version {
            major: 1, minor: 5, ..
        } => Ok(pulseq_1_5::file.parse(source)?),
        _ => Err(error::ParseError::UnsupportedVersion(version)),
    }
}

#[derive(Debug)]
pub enum Section {
    Version(Version),
    Signature(Signature),
    Definitions(Vec<(String, String)>),
    Blocks(Vec<Block>),
    Rfs(Vec<Rf>),
    Gradients(Vec<Gradient>),
    Traps(Vec<Trap>),
    Adcs(Vec<Adc>),
    Delays(Vec<Delay>),
    ExtensionRefs(Vec<ExtensionRef>),
    ExtensionSpecs(Vec<ExtensionSpec>),
    Shapes(Vec<Shape>),
}

#[derive(Debug)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub revision: u32,
    pub rev_suppl: Option<String>,
}

impl Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}.{}.{}{}",
            self.major,
            self.minor,
            self.revision,
            self.rev_suppl.as_deref().unwrap_or("")
        )
    }
}

#[derive(Debug)]
pub struct Signature {
    pub typ: String,
    pub hash: String,
}

#[derive(Debug)]
pub enum BlockDuration {
    Duration(u32),
    DelayId(u32),
}

#[derive(Debug)]
pub struct Block {
    pub id: u32,
    pub dur: BlockDuration,
    pub rf: u32,
    pub gx: u32,
    pub gy: u32,
    pub gz: u32,
    pub adc: u32,
    pub ext: u32,
}

#[derive(Debug)]
pub struct Rf {
    pub id: u32,
    /// `Hz`
    pub amp: f64,
    pub mag_id: u32,
    pub phase_id: u32,
    /// Sentinel values: `0` = uniform centers `[0.5, 1.5, …, N-0.5]`,
    /// `-1` (pulseq 1.5+) = half-tick grid `[0.5, 1.0, 1.5, …, N-0.5]` with
    /// `M = 2N-1` samples, positive = id of a custom time shape.
    pub time_id: i32,
    /// `s` (from pulseq: `us`)
    pub center: Option<f64>,
    /// `s` (from pulseq: `us`)
    pub delay: f64,
    /// relative to system frequency
    pub freq_rel: f64,
    /// offset to system frequency
    pub phase_rel: f64,
    /// `Hz` (offset to system frequency)
    pub freq_off: f64,
    /// `rad` (offset to system frequency)
    pub phase_off: f64,
    /// shim_mag_ID, shim_phase_ID
    pub shim_id: Option<(u32, u32)>,
    /// use - parsed from initial char of use identifier
    pub rf_use: RfUse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RfUse {
    Excitation,
    Refocusing,
    Inversion,
    Saturation,
    Preparation,
    Other,
    Undefined,
}

impl Display for RfUse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            RfUse::Excitation => "Excitation",
            RfUse::Refocusing => "Refocusing",
            RfUse::Inversion => "Inversion",
            RfUse::Saturation => "Saturation",
            RfUse::Preparation => "Preparation",
            RfUse::Other => "Other",
            RfUse::Undefined => "Undefined",
        })
    }
}

#[derive(Debug)]
pub struct Gradient {
    pub id: u32,
    /// `Hz/m`
    pub amp: f64,
    /// `Hz/m` - amplitude at the start of the gradient
    pub first: Option<f64>,
    /// `Hz/m` - amplitude at the end of the gradient
    pub last: Option<f64>,
    pub shape_id: u32,
    /// Sentinel values: `0` = uniform centers `[0.5, 1.5, …, N-0.5]`,
    /// `-1` (pulseq 1.5+) = half-tick grid `[0.5, 1.0, 1.5, …, N-0.5]` with
    /// `M = 2N-1` samples, positive = id of a custom time shape.
    pub time_id: i32,
    /// `s` (from pulseq: `us`)
    pub delay: f64,
}

#[derive(Debug)]
pub struct Trap {
    pub id: u32,
    /// `Hz/m`
    pub amp: f64,
    /// `s` (from pulseq: `us`)
    pub rise: f64,
    /// `s` (from pulseq: `us`)
    pub flat: f64,
    /// `s` (from pulseq: `us`)
    pub fall: f64,
    /// `s` (from pulseq: `us`)
    pub delay: f64,
}

#[derive(Debug)]
pub struct Adc {
    pub id: u32,
    pub num: u32,
    /// `s` (from pulseq: `ns`)
    pub dwell: f64,
    /// `s` (from pulseq: `us`)
    pub delay: f64,
    /// relative to system frequency
    pub freq_rel: f64,
    /// relative to system frequency
    pub phase_rel: f64,
    /// `Hz` (offset to system frequency)
    pub freq_off: f64,
    /// `rad` (offset to system frequency)
    pub phase_off: f64,
    /// optional per-sample adc phase - WIP: no examples found
    pub phase_shape_id: u32,
}

#[derive(Debug)]
pub struct Delay {
    pub id: u32,
    /// `s` (from pulseq: `us`)
    pub delay: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct ExtensionRef {
    pub id: u32,
    pub spec_id: u32,
    pub obj_id: u32,
    pub next: u32,
}

#[derive(Debug)]
pub struct ExtensionSpec {
    pub id: u32,
    pub name: String,
    pub instances: Vec<ExtensionObject>,
}

#[derive(Debug)]
pub struct ExtensionObject {
    pub id: u32,
    pub data: String,
}

#[derive(Debug)]
pub struct Shape {
    pub id: u32,
    pub samples: Vec<f64>,
}
