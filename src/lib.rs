/// The `raw` pulseq data as parsed directly from a .seq file. Contains blocks,
/// events, shapes and extensions, all indexed by their IDs. The seq structures
/// are modeled to support all pulseq versions, missing data added in later
/// versions of pulseq will be filled with default values for earlier files.
pub mod raw;

/// The `seq` module converts the raw data into a more ideomatic model where
/// IDs are replaced with pointers and known definitions and extensions are
/// parsed. The loose collection of `raw` section is converted into a stricter
/// structure. Some newer pulseq requirements are enforced in this step.
pub mod seq;

/// The `int`erpreted sequence transforms the parsed data into what the scanner
/// would actually execute. Therefore it does the following:
/// 1. apply FOV scaling, rotation and position (respecting the NOSCL, NOROT
///    and NOPOS labels)
/// 2. compute labels for each ADC
/// 3. compute soft delays (takes arbitrary input vars!)
/// 4. unify rel. and offset freq / phase using larmor frequency
/// 5. apply the rotation extension
/// 6. store `Once` and `Pmc` flags as well as triggers in the blocks
/// 7. unifying shims stored directly in the RF
pub mod int;

/// All errors that can occur while parsing, converting and interpreting a
/// sequence, and the warnings of the interpreter.
pub mod error;
pub use error::Error;
