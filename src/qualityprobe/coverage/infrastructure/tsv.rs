//! Tabular inputs have distinct whitespace rules for identifiers and literal excerpts.
use super::{
    contents,
    design::{self, SPEC_HEADER},
};
use crate::domain::{Evidence, Outcome, Specification};
use std::path::Path;

/// Append validated fields without allocating a formatted string for each row.
pub(crate) fn push_row<const N: usize>(output: &mut String, fields: [&str; N]) {
    for (column, field) in fields.into_iter().enumerate() {
        if column != 0 {
            output.push('\t');
        }
        output.push_str(field);
    }
    output.push('\n');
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
        let expected = design::load(design_path.unwrap_or_else(|| super::parent_dir(path)))?;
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
