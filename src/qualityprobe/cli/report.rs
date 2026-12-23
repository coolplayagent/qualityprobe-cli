//! The same report format is used by verify, coverage and inspect.
use coverage::domain::{Entry, Report, Status, Totals};
use std::io::{self, Write};
use std::path::Path;

pub(super) fn show_assertions(out: &mut impl Write, entry: &Entry, prefix: &str) -> io::Result<()> {
    for (case, outcome) in &entry.assertions {
        writeln!(out, "  {prefix}{}\t{case}", outcome.name())?;
    }
    for property in &entry.properties {
        writeln!(
            out,
            "  {prefix}property\tpytest.xml {}\tchecked={}\tunchecked={}",
            property.name, property.checked, property.unchecked
        )?;
        if let Some(input) = &property.first_unchecked {
            writeln!(out, "  {prefix}unchecked\t{input}")?;
        }
        for example in &property.examples {
            let status = match example.status {
                Status::Pass => "PASS",
                Status::Fail => "FAIL",
                Status::Missing => "MISSING",
            };
            writeln!(
                out,
                "  {prefix}example\t{status}\t{}\t{}",
                example.label, example.input
            )?;
        }
        for example in &property.counterexamples {
            writeln!(out, "  {prefix}counterexample\t{}", example.input)?;
            writeln!(out, "  {prefix}assertion\t{}", example.assertion)?;
        }
        if !property.rechecked.is_empty() {
            writeln!(out, "  {prefix}rechecked\t{}", property.rechecked.len())?;
        }
    }
    Ok(())
}

pub(super) fn print_report(
    report: &Report,
    source: Option<&Path>,
    problems_only: bool,
    out: &mut impl Write,
) -> io::Result<Totals> {
    let totals = report.totals();
    writeln!(out, "Coverage: {}/{}", totals.covered, totals.confirmed)?;
    writeln!(out, "Reach: {}/{}", totals.reached, totals.confirmed)?;
    match source {
        Some(path) => writeln!(out, "Design: {}", path.display())?,
        None => writeln!(out, "Input: legacy TSV (self-reported evidence)")?,
    }
    if let Some(binding) = report.binding {
        writeln!(out, "Binding: {}", binding.name())?;
    }
    if let Some((present, total)) = report.required_bindings {
        writeln!(out, "Required bindings present: {present}/{total}")?;
    }
    for entry in &report.entries {
        let status = if entry.pending() {
            "PENDING"
        } else {
            match entry.status() {
                Status::Pass if problems_only => continue,
                Status::Pass => "PASS",
                Status::Fail => "FAIL",
                Status::Missing => "MISSING",
            }
        };
        writeln!(
            out,
            "{status}\t{}\t{}",
            entry.spec.id, entry.spec.expectation
        )?;
        if let Some(source) = &entry.spec.source {
            writeln!(
                out,
                "  source\t{} § {}\tmodule: {}",
                source.document, source.section, source.module
            )?;
        }
        for case in &entry.absent {
            writeln!(out, "  absent\t{case}")?;
        }
        show_assertions(out, entry, "")?;
    }
    Ok(totals)
}
