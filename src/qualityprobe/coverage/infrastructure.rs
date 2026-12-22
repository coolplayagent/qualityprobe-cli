use crate::design::{self, SPEC_HEADER};
use crate::domain::{Evidence, Outcome, Specification};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::Path;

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
    save_atomic(path, text, true)
}

pub(crate) fn create_atomic(path: &Path, text: &str) -> Result<(), String> {
    save_atomic(path, text, false)
}

fn save_atomic(path: &Path, text: &str, replace: bool) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let save = || -> std::io::Result<()> {
        fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(text.as_bytes())?;
        if replace {
            file.persist(path)?;
        } else {
            file.persist_noclobber(path)?;
        }
        Ok(())
    };
    save().map_err(|e| format!("{}: {e}", path.display()))
}

pub(crate) fn contents(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

pub(crate) fn rows<'a, T, const N: usize>(
    path: &Path,
    text: &'a str,
    header: Option<&str>,
    mut parse: impl FnMut([&'a str; N]) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    numbered_rows(path, text, header, |_, fields| parse(fields))
}

pub(crate) fn numbered_rows<'a, T, const N: usize>(
    path: &Path,
    text: &'a str,
    header: Option<&str>,
    mut parse: impl FnMut(usize, [&'a str; N]) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    literal_rows(path, text, header, |line, fields| {
        parse(line, fields.map(str::trim))
    })
}

/// Preserve significant whitespace in build identifiers, paths and code excerpts.
/// Only blank fields are rejected. Existing imports trim at their own boundary.
pub(crate) fn literal_rows<'a, T, const N: usize>(
    path: &Path,
    text: &'a str,
    header: Option<&str>,
    mut parse: impl FnMut(usize, [&'a str; N]) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    let mut lines = text
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.is_empty());
    if let Some(header) = header {
        if lines.next().map(|(_, line)| line) != Some(header) {
            return Err(format!(
                "{}: expected TSV header {header:?}",
                path.display()
            ));
        }
    }
    lines
        .map(|(index, line)| {
            let location = || format!("{}:{}", path.display(), index + 1);
            if line.chars().any(|c| c != '\t' && c.is_control()) {
                return Err(format!(
                    "{}: control character inside a TSV row",
                    location()
                ));
            }
            let invalid = || format!("{}: expected {N} nonempty tab-separated fields", location());
            let mut values = line.split('\t');
            let fields = std::array::from_fn(|_| values.next().unwrap_or_default());
            if values.next().is_some() || fields.iter().any(|s| s.trim().is_empty()) {
                return Err(invalid());
            }
            parse(index + 1, fields).map_err(|error| format!("{}: {error}", location()))
        })
        .collect()
}

pub fn read_specs(path: &Path, design_path: Option<&Path>) -> Result<Vec<Specification>, String> {
    let text = contents(path)?;
    if text.lines().find(|l| !l.is_empty()) == Some(SPEC_HEADER) {
        let default = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let expected = design::load(design_path.unwrap_or(default))?;
        // The common case is byte-identical to our canonical export. Fall back
        // to the row parser for CRLF, reordering and detailed drift diagnostics.
        if text == design::export(&expected)? {
            return Ok(expected);
        }
        let specs = snapshot_rows(path, &text)?;
        design::check(&expected, &specs)?;
        return Ok(specs);
    }
    if design_path.is_some() {
        return Err(format!(
            "{}: design verification requires the source-bound TSV header",
            path.display()
        ));
    }
    rows(path, &text, None, |[id, expectation]| {
        Ok(Specification {
            id: id.to_owned(),
            expectation: expectation.to_owned(),
            source: None,
        })
    })
}

/// A source path identifies the original file. A leading space can distinguish
/// two different documents even though Markdown trims table cell padding.
pub(crate) fn snapshot_rows(path: &Path, text: &str) -> Result<Vec<Specification>, String> {
    literal_rows(
        path,
        text,
        Some(SPEC_HEADER),
        |_, [id, doc, section, module, description]| {
            Ok(design::from_fields([
                id.trim(),
                doc,
                section.trim(),
                module.trim(),
                description.trim(),
            ]))
        },
    )
}

pub fn read_evidence(path: &Path) -> Result<Vec<Evidence>, String> {
    rows(
        path,
        &contents(path)?,
        None,
        |[spec_id, assertion, result]| {
            let outcome = match result {
                "pass" => Outcome::Pass,
                "fail" => Outcome::Fail,
                _ => return Err(format!("unknown outcome '{result}', expected pass or fail")),
            };
            Ok(Evidence {
                spec_id: spec_id.into(),
                assertion: assertion.into(),
                outcome,
            })
        },
    )
}
