//! Filesystem, document formats and external test runner adapters.
pub(crate) mod archive;
pub(crate) mod citations;
pub mod design;
pub(crate) mod junit;
pub(crate) mod plan;
pub(crate) mod pytest;
mod tsv;

pub(crate) use tsv::{literal_rows, numbered_rows, push_row, rows, snapshot_rows};
pub use tsv::{read_evidence, read_specs};

use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Paths are relative to the consumer project root.
pub const WORKSPACE: &str = ".ai/qualityprobe";

pub(crate) fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(crate) fn file_digest(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut hash = Sha256::new();
    std::io::copy(&mut file, &mut hash).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(format!("{:x}", hash.finalize()))
}

/// Only replace the destination after all bytes have been written.
pub fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    save_atomic(path, text, WriteMode::Replace(&[]))
}

pub fn write_export(path: &Path, text: &str, inputs: &[PathBuf]) -> Result<(), String> {
    save_atomic(path, text, WriteMode::Replace(inputs))
}

pub(crate) fn create_atomic(path: &Path, text: &str) -> Result<(), String> {
    save_atomic(path, text, WriteMode::Create)
}

#[derive(Clone, Copy)]
enum WriteMode<'a> {
    Create,
    Replace(&'a [PathBuf]),
}

fn protect_inputs(path: &Path, inputs: &[PathBuf]) -> Result<(), String> {
    if inputs.is_empty() {
        return Ok(());
    }
    let target = match path.canonicalize() {
        Ok(path) => path,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    for input in inputs {
        let source = input
            .canonicalize()
            .map_err(|e| format!("{}: {e}", input.display()))?;
        if source == target {
            return Err("output would overwrite the input file".into());
        }
    }
    Ok(())
}

fn save_atomic(path: &Path, text: &str, mode: WriteMode<'_>) -> Result<(), String> {
    let parent = parent_dir(path);
    fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", path.display()))?;
    if let WriteMode::Replace(inputs) = mode {
        // A path like new/../source.spec.md can resolve only after creating new/.
        protect_inputs(path, inputs)?;
    }
    let save = || -> std::io::Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(text.as_bytes())?;
        match mode {
            WriteMode::Create => file.persist_noclobber(path)?,
            WriteMode::Replace(_) => file.persist(path)?,
        };
        Ok(())
    };
    save().map_err(|e| format!("{}: {e}", path.display()))
}

pub(crate) fn contents(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// A bare filename has an empty parent in Rust. Resolve it against the working directory.
pub(crate) fn parent_dir(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}
