//! Parses every `.seq` file found below `tests/seqs/` and `assets/` and
//! converts it into an interpreted sequence. Each file becomes its own test,
//! so new files are picked up without touching this code.
//!
//! Filter like any other test, e.g. `cargo test --test seq_files 1.5.0`.
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use libtest_mimic::{Arguments, Failed, Trial};
use pulseq::{int, seq::Sequence};

const DIRS: [&str; 2] = ["tests/seqs", "assets"];

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "seq") {
            out.push(path);
        }
    }
}

fn check(path: &Path) -> Result<(), Failed> {
    let seq = Sequence::from_file(path).map_err(|err| format!("seq: {err}"))?;
    int::Sequence::from_seq(
        &seq,
        int::Transform::default(),
        42_577_468.8,
        HashMap::new(),
    )
    .map_err(|err| format!("int: {err}"))?;
    Ok(())
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in DIRS {
        collect(&root.join(dir), &mut files);
    }
    files.sort();
    assert!(!files.is_empty(), "no .seq files found in {DIRS:?}");

    let trials = files
        .into_iter()
        .map(|path| {
            let name = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .display()
                .to_string();
            Trial::test(name, move || check(&path))
        })
        .collect();

    libtest_mimic::run(&Arguments::from_args(), trials).exit();
}
