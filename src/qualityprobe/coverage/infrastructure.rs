pub mod bazel;

use crate::design::{self, SPEC_HEADER};
use crate::domain::{Evidence, Outcome, Specification};
use crate::plan::{Binding, Method, TestCase};
use std::fs;
use std::io::Write;
use std::path::Path;

pub const PLAN_HEADER: &str = "spec_id\tmethod\ttarget\tassertion";

/// Only replace the destination after all bytes have been written.
pub fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let save = || -> std::io::Result<()> {
        fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(text.as_bytes())?;
        file.persist(path)?;
        Ok(())
    };
    save().map_err(|e| format!("{}: {e}", path.display()))
}

pub(crate) fn contents(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

pub(crate) fn rows<T, const N: usize>(
    path: &Path,
    text: &str,
    header: Option<&str>,
    parse: impl Fn([&str; N]) -> Result<T, String>,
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
            let fields: [&str; N] = line
                .split('\t')
                .map(str::trim)
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| invalid())?;
            if fields.contains(&"") {
                return Err(invalid());
            }
            parse(fields).map_err(|error| format!("{}: {error}", location()))
        })
        .collect()
}

pub fn read_specs(path: &Path, design_path: Option<&Path>) -> Result<Vec<Specification>, String> {
    let text = contents(path)?;
    if text.lines().find(|l| !l.is_empty()) == Some(SPEC_HEADER) {
        let specs = rows(path, &text, Some(SPEC_HEADER), |f| {
            Ok(design::from_fields(f))
        })?;
        let default = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        design::check(&design::load(design_path.unwrap_or(default))?, &specs)?;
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

pub fn read_plan(path: &Path) -> Result<Vec<Binding>, String> {
    let text = contents(path)?;
    let header = text
        .lines()
        .find(|l| !l.is_empty())
        .filter(|l| *l == PLAN_HEADER);
    rows(path, &text, header, |[spec_id, method, target, name]| {
        Ok(Binding {
            spec_id: spec_id.into(),
            method: Method::parse(method)?,
            case: TestCase::new(target, name)?,
        })
    })
}
