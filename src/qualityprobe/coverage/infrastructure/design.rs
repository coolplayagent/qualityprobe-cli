//! Extract declared requirements from their authoritative Markdown documents.
mod markdown;
mod table;
#[cfg(test)]
mod tests;

pub use markdown::parse_document;

use crate::domain::{Source, Specification};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const SPEC_HEADER: &str = "spec_id\tsource_doc\tsection\tmodule\tdescription";
const MARKER: &str = "<!-- qualityprobe:requirements -->";

pub fn fields(spec: &Specification) -> Result<[&str; 5], String> {
    let source = spec
        .source
        .as_ref()
        .ok_or("expected a source-bound specification")?;
    Ok([
        &spec.id,
        &source.document,
        &source.section,
        &source.module,
        &spec.expectation,
    ])
}

pub fn from_fields([id, document, section, module, description]: [&str; 5]) -> Specification {
    Specification {
        id: id.into(),
        expectation: description.into(),
        source: Some(Source {
            document: document.into(),
            section: section.into(),
            module: module.into(),
        }),
    }
}

pub fn export(specs: &[Specification]) -> Result<String, String> {
    let mut output = format!("{SPEC_HEADER}\n");
    for spec in specs {
        super::push_row(&mut output, fields(spec)?);
    }
    Ok(output)
}

fn files_under(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_dir() && entry.file_name() != ".git" && entry.file_name() != ".ai" {
            files_under(&path, files)?;
        } else if entry.file_name().to_string_lossy().ends_with(".spec.md") {
            if !kind.is_file() {
                return Err(format!(
                    "expected regular spec document: {}",
                    path.display()
                ));
            }
            files.push(path);
        }
    }
    Ok(())
}

/// Keep the original input path and every document read, even those with no requirements.
pub struct Design {
    pub specs: Vec<Specification>,
    pub inputs: Vec<PathBuf>,
}

pub fn load(root: &Path) -> Result<Vec<Specification>, String> {
    Ok(load_with_inputs(root)?.specs)
}

pub fn load_with_inputs(root: &Path) -> Result<Design, String> {
    let mut files = Vec::new();
    let single_file = root.is_file();
    let base = if single_file {
        files.push(root.to_path_buf());
        root.parent().unwrap_or(Path::new("."))
    } else {
        files_under(root, &mut files)?;
        root
    };
    files.sort();
    if files.is_empty() {
        return Err(format!(
            "{}: no *.spec.md design documents found",
            root.display()
        ));
    }
    let mut specs = Vec::new();
    for path in &files {
        let name = path
            .strip_prefix(base)
            .ok()
            .and_then(Path::to_str)
            .filter(|p| !p.chars().any(char::is_control))
            .ok_or("invalid source path")?
            .replace(std::path::MAIN_SEPARATOR, "/");
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let parsed = parse_document(&name, &text).map_err(|e| format!("{name}: {e}"))?;
        if specs.is_empty() {
            specs = parsed;
        } else {
            specs.extend(parsed);
        }
    }
    if specs.is_empty() {
        return Err(format!(
            "{}: no declared requirement tables",
            root.display()
        ));
    }
    index(specs.iter())?;
    // Also protect the directory itself when an output symlink resolves to it.
    if !single_file {
        files.push(root.to_path_buf());
    }
    Ok(Design {
        specs,
        inputs: files,
    })
}

fn index<'a>(
    specs: impl ExactSizeIterator<Item = &'a Specification>,
) -> Result<HashMap<&'a str, &'a Specification>, String> {
    let mut by_id = HashMap::with_capacity(specs.len());
    for s in specs {
        if let Some(other) = by_id.insert(s.id.as_str(), s) {
            return Err(format!(
                "duplicate specification ID '{}' in {:?} and {:?}",
                s.id, other.source, s.source
            ));
        }
    }
    Ok(by_id)
}

pub fn check(expected: &[Specification], actual: &[Specification]) -> Result<(), String> {
    if expected == actual {
        return index(expected.iter()).map(|_| ());
    }
    check_rows(expected, actual.iter())
}

/// Compare borrowed rows from either a TSV or an archive, in stable diagnostic order.
pub(crate) fn check_rows<'a>(
    expected: &[Specification],
    actual: impl ExactSizeIterator<Item = &'a Specification>,
) -> Result<(), String> {
    let mut expected: Vec<_> = index(expected.iter())?.into_iter().collect();
    let mut actual = index(actual)?;
    expected.sort_unstable_by_key(|&(id, _)| id);
    let mut differences = Vec::new();
    for (id, original) in expected {
        match actual.remove(id) {
            None => differences.push(format!("{id}: missing from specs.tsv")),
            Some(row) => {
                for ((key, want), got) in SPEC_HEADER
                    .split('\t')
                    .zip(fields(original)?)
                    .zip(fields(row)?)
                {
                    if want != got {
                        differences.push(format!("{id}: {key}: design={want:?}, TSV={got:?}"));
                    }
                }
            }
        }
    }
    let mut extra: Vec<_> = actual.into_keys().collect();
    extra.sort_unstable();
    for id in extra {
        differences.push(format!("{id}: not declared in design"));
    }
    if differences.is_empty() {
        Ok(())
    } else {
        Err(differences.join("\n"))
    }
}
