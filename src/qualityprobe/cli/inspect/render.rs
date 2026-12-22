use crate::cli::report::print_report;
use coverage::domain::{Specification, Totals};
use coverage::implementation::{Disposition, Review};
use coverage::inspection::{Inspection, Mismatch, Target};
use std::io::{self, Write};
use std::path::Path;

fn show_spec(out: &mut impl Write, side: &str, spec: &Specification) -> io::Result<()> {
    let source = spec.source.as_ref().expect("inspected design has a source");
    writeln!(
        out,
        "  {side}\t{}\t{} § {}\t{}",
        spec.id, source.document, source.section, spec.expectation
    )
}

fn show_review(
    out: &mut impl Write,
    review: &Review<'_>,
    confirmed: usize,
    problems_only: bool,
) -> io::Result<()> {
    let mapped = review.mapped_count();
    writeln!(
        out,
        "Implementation links: {}/{confirmed}",
        confirmed - review.missing.len()
    )?;
    writeln!(out, "Mapped behaviors: {mapped}/{}", review.behaviors.len())?;
    for spec in &review.missing {
        writeln!(
            out,
            "MISSING_IMPLEMENTATION\t{}\t{}",
            spec.id, spec.expectation
        )?;
        show_spec(out, "design", spec)?;
    }
    for b in &review.behaviors {
        let (label, target) = match &b.disposition {
            Disposition::Aligned(_) if problems_only => continue,
            Disposition::Aligned(spec) => ("IMPLEMENTATION_ALIGNED", spec.id.as_str()),
            Disposition::Conflict(spec) => ("IMPLEMENTATION_CONFLICT", spec.id.as_str()),
            Disposition::Pending(spec) => ("IMPLEMENTATION_PENDING", spec.id.as_str()),
            Disposition::Excluded(reason) => ("IMPLEMENTATION_EXCLUDED", reason.as_str()),
            Disposition::Unmapped => ("UNMAPPED_BEHAVIOR", "-"),
        };
        writeln!(
            out,
            "{label}\t{}\t{target}\t{}\t{}",
            b.id, b.location, b.observation
        )?;
        if let Disposition::Conflict(spec) | Disposition::Pending(spec) = b.disposition {
            show_spec(out, "design", spec)?;
        }
    }
    Ok(())
}

fn show_changes(out: &mut impl Write, inspection: &Inspection) -> io::Result<()> {
    writeln!(
        out,
        "Confirmed specifications: {} -> {}",
        inspection.previous_count, inspection.confirmed_count
    )?;
    for change in &inspection.changes {
        writeln!(out, "{}\t{}", change.kind, change.id())?;
        if let Some(old) = change.before {
            show_spec(out, "before", old)?;
        }
        if let Some(new) = change.after {
            show_spec(out, "after", new)?;
        }
        if let Some(reference) = inspection.decision_for(change) {
            writeln!(out, "  decision_ref\t{reference}")?;
        }
    }
    if let Some((provided, required)) = inspection.required_references {
        writeln!(out, "Required decision references: {provided}/{required}")?;
    }
    Ok(())
}

fn show_mismatches(out: &mut impl Write, issues: &[Mismatch]) -> io::Result<()> {
    for issue in issues {
        match issue {
            Mismatch::Revision => writeln!(out, "REVISION_MISMATCH")?,
            Mismatch::Baseline(reason) => writeln!(out, "BASELINE_MISMATCH\n{reason}")?,
            Mismatch::CasePlan { expected, archived } => {
                let actual = archived.as_deref().unwrap_or("not recorded");
                writeln!(out, "CASE_PLAN_MISMATCH\n  expected SHA-256: {expected}\n  archived SHA-256: {actual}")?;
            }
        }
    }
    Ok(())
}

pub(super) fn show(
    out: &mut impl Write,
    target: &Target,
    inspection: &Inspection,
    current: &[Specification],
    design_path: &Path,
    problems_only: bool,
) -> io::Result<Option<Totals>> {
    show_changes(out, inspection)?;
    writeln!(
        out,
        "Target revision: {}\nEvidence: {}",
        target.revision,
        target.evidence.display()
    )?;
    if let Some(review) = &inspection.implementation {
        show_review(out, review, inspection.confirmed_count, problems_only)?;
    }
    if let Some(archive) = &inspection.archive {
        writeln!(out, "Archive: {}", archive.directory.display())?;
        writeln!(out, "Archived revision: {}", archive.revision)?;
        match &archive.report {
            Ok(report) => {
                let totals = print_report(report, Some(design_path), problems_only, out)?;
                return Ok(Some(totals));
            }
            Err(issues) => show_mismatches(out, issues)?,
        }
    } else {
        writeln!(out, "NO_EVIDENCE")?;
    }
    for spec in current {
        let status = if spec.pending() { "PENDING" } else { "MISSING" };
        writeln!(out, "{status}\t{}\t{}", spec.id, spec.expectation)?;
    }
    Ok(None)
}
