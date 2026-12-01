use crate::domain::{Evidence, Outcome, Specification};
use std::fs;
use std::path::Path;

fn read_rows<T, const N: usize>(
    path: &Path,
    parse: impl Fn([&str; N]) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    let contents =
        fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut rows = Vec::new();
    for (index, line) in contents.lines().enumerate() {
        if line.is_empty() {
            continue;
        }
        let location = || format!("{}:{}", path.display(), index + 1);
        let invalid_fields =
            || format!("{}: expected {N} nonempty tab-separated fields", location());
        let fields: [&str; N] = line
            .split('\t')
            .map(str::trim)
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| invalid_fields())?;
        if fields.contains(&"") {
            return Err(invalid_fields());
        }
        rows.push(parse(fields).map_err(|error| format!("{}: {error}", location()))?);
    }
    Ok(rows)
}

pub fn read_specs(path: &Path) -> Result<Vec<Specification>, String> {
    read_rows(path, |[id, expectation]| {
        Ok(Specification {
            id: id.to_owned(),
            expectation: expectation.to_owned(),
        })
    })
}

pub fn read_evidence(path: &Path) -> Result<Vec<Evidence>, String> {
    read_rows(path, |[spec_id, assertion, result]| {
        let outcome = match result {
            "pass" => Outcome::Pass,
            "fail" => Outcome::Fail,
            _ => return Err(format!("unknown outcome '{result}', expected pass or fail")),
        };
        Ok(Evidence {
            spec_id: spec_id.to_owned(),
            assertion: assertion.to_owned(),
            outcome,
        })
    })
}
