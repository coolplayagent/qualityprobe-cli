//! Compare a changed specification and any preserved specifications.
use super::{is_value, report::show_assertions, CliResult, USAGE};
use coverage::challenge::{self, Comparison};
use coverage::design;
use coverage::infrastructure::WORKSPACE;
use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

pub(super) fn run(args: &[OsString], out: &mut impl Write) -> CliResult<u8> {
    let [id, design, test, before, after, flags @ ..] = args else {
        return Err(USAGE.into());
    };
    let mut artifacts = None;
    let mut preserve = Vec::new();
    for pair in flags.chunks(2) {
        match pair {
            [flag, path] if flag == "--artifacts" && artifacts.is_none() && is_value(path) => {
                artifacts = Some(Path::new(path));
            }
            [flag, spec] if flag == "--preserve" && is_value(spec) => {
                preserve.push(spec.to_str().ok_or("specification ID must be UTF-8")?);
            }
            _ => return Err(USAGE.into()),
        }
    }
    let id = id.to_str().ok_or("specification ID must be UTF-8")?;
    let comparison = challenge::run(
        artifacts.unwrap_or_else(|| Path::new(WORKSPACE)),
        design::load(Path::new(design))?,
        id,
        &preserve,
        Path::new(test),
        Path::new(before),
        Path::new(after),
    )?;
    show_comparison(&comparison, out)
}

fn show_comparison(comparison: &Comparison, out: &mut impl Write) -> CliResult<u8> {
    let (before, after) = comparison.target();
    let mut success = comparison.distinguished();
    let verdict = if success {
        "DISTINGUISHED"
    } else {
        "NOT_DISTINGUISHED"
    };
    writeln!(out, "{verdict}\t{}", before.spec.id)?;
    if !before.properties.is_empty() || !after.properties.is_empty() {
        if let Some(source) = &before.spec.source {
            writeln!(
                out,
                "  design\t{} § {}\t{}",
                source.document, source.section, before.spec.expectation
            )?;
        }
    }
    for (phase, entry) in [("before", before), ("after", after)] {
        let directory = comparison.directory.join(phase);
        writeln!(
            out,
            "{phase}\t{:?}\t{}",
            entry.status(),
            directory.display()
        )?;
        show_assertions(out, entry, "")?;
    }
    for (case, input) in comparison.unverified_counterexamples() {
        writeln!(out, "UNVERIFIED_COUNTEREXAMPLE\t{case}\t{input}")?;
    }
    for (before, after, passed) in comparison.preserved() {
        let verdict = if passed { "PRESERVED" } else { "NOT_PRESERVED" };
        writeln!(
            out,
            "{verdict}\t{}\tbefore={:?}\tafter={:?}",
            before.spec.id,
            before.status(),
            after.status()
        )?;
        if !passed {
            show_assertions(out, before, "before\t")?;
            show_assertions(out, after, "after\t")?;
        }
        success &= passed;
    }
    Ok(u8::from(!success))
}
