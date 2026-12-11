use coverage::domain::Specification;
use coverage::infrastructure::WORKSPACE;
use coverage::{audit, design, inspection};
use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

const USAGE: &str = "qualityprobe-cli inspect BEFORE_DESIGN DESIGN --revision BUILD_ID [--evidence EVIDENCE.tsv] [--decisions DECISIONS.tsv]";

fn show_spec(out: &mut impl Write, side: &str, spec: &Specification) -> std::io::Result<()> {
    let source = spec.source.as_ref().expect("inspected design has a source");
    writeln!(
        out,
        "  {side}\t{}\t{} § {}\t{}",
        spec.id, source.document, source.section, spec.expectation
    )
}

pub fn run(args: &[OsString], out: &mut impl Write) -> Result<u8, String> {
    if matches!(args, [help] if help == "--help" || help == "-h") {
        writeln!(out, "{USAGE}").map_err(|e| e.to_string())?;
        return Ok(0);
    }
    let [before_path, design_path, flags @ ..] = args else {
        return Err(USAGE.into());
    };
    let mut revision = None;
    let mut evidence = None;
    let mut decisions = None;
    for pair in flags.chunks(2) {
        let [flag, value] = pair else {
            return Err(USAGE.into());
        };
        if value.is_empty() {
            return Err(USAGE.into());
        }
        match flag.to_str() {
            Some("--revision") if revision.is_none() => {
                let id = value.to_str().ok_or("revision must be UTF-8")?;
                if id.trim() != id || id.chars().any(char::is_control) {
                    return Err("expected a nonempty one-line revision".into());
                }
                revision = Some(id);
            }
            Some("--evidence") if evidence.is_none() => evidence = Some(Path::new(value)),
            Some("--decisions") if decisions.is_none() => decisions = Some(Path::new(value)),
            _ => return Err(USAGE.into()),
        }
    }
    let revision = revision.ok_or(USAGE)?;
    let default_evidence = Path::new(WORKSPACE).join("evidence.tsv");
    let evidence = evidence.unwrap_or(&default_evidence);
    let before = design::load(Path::new(before_path))?;
    let current = design::load(Path::new(design_path))?;
    let decisions = decisions
        .map(inspection::decisions)
        .transpose()?
        .unwrap_or_default();
    let archive = match evidence.try_exists().map_err(|e| e.to_string())? {
        true => Some(
            audit::review_archive(None, evidence)
                .map_err(|e| format!("{}: {e}", evidence.display()))?,
        ),
        false => None,
    };

    let write = |e: std::io::Error| e.to_string();
    let confirmed = |specs: &[Specification]| specs.iter().filter(|s| !s.pending()).count();
    writeln!(
        out,
        "Confirmed specifications: {} -> {}",
        confirmed(&before),
        confirmed(&current)
    )
    .map_err(write)?;
    for change in inspection::compare(&before, &current) {
        writeln!(out, "{}\t{}", change.kind, change.id()).map_err(write)?;
        if let Some(old) = change.before {
            show_spec(out, "before", old).map_err(write)?;
        }
        if let Some(new) = change.after {
            show_spec(out, "after", new).map_err(write)?;
        }
        if let Some(reference) = decisions.get(change.id()) {
            writeln!(out, "  decision_ref\t{reference}").map_err(write)?;
        } else if change.needs_decision() {
            writeln!(out, "  decision_ref\tNEEDS_REVIEW").map_err(write)?;
        }
    }
    writeln!(
        out,
        "Target revision: {revision}\nEvidence: {}",
        evidence.display()
    )
    .map_err(write)?;
    if let Some(archive) = archive {
        writeln!(out, "Archive: {}", archive.directory.display()).map_err(write)?;
        writeln!(out, "Archived revision: {}", archive.revision).map_err(write)?;
        let matches_revision = archive.revision == revision;
        let archived_specs: Vec<_> = archive
            .report
            .entries
            .iter()
            .map(|e| e.spec.clone())
            .collect();
        let baseline = design::check(&current, &archived_specs);
        if !matches_revision {
            writeln!(out, "REVISION_MISMATCH").map_err(write)?;
        }
        if let Err(reason) = &baseline {
            writeln!(out, "BASELINE_MISMATCH\n{reason}").map_err(write)?;
        }
        if matches_revision && baseline.is_ok() {
            super::print_report(&archive.report, Some(Path::new(design_path)), out)
                .map_err(write)?;
            let total = archive.report.confirmed();
            return Ok(u8::from(total == 0 || archive.report.covered() < total));
        }
    } else {
        writeln!(out, "NO_EVIDENCE").map_err(write)?;
    }
    for spec in &current {
        let status = if spec.pending() { "PENDING" } else { "MISSING" };
        writeln!(out, "{status}\t{}\t{}", spec.id, spec.expectation).map_err(write)?;
    }
    Ok(1)
}
