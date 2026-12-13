use coverage::domain::Specification;
use coverage::infrastructure::WORKSPACE;
use coverage::{audit, design, inspection};
use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

const USAGE: &str = "qualityprobe-cli inspect BEFORE_DESIGN DESIGN --revision BUILD_ID [--evidence EVIDENCE.tsv] [--decisions DECISIONS.tsv] [--require-decisions] [--case-plan FILE] [--problems-only]";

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
    let mut case_plan = None;
    let mut require_decisions = false;
    let mut problems_only = false;
    let mut flags = flags.iter();
    while let Some(flag) = flags.next() {
        if flag == "--require-decisions" && !require_decisions {
            require_decisions = true;
            continue;
        }
        if flag == "--problems-only" && !problems_only {
            problems_only = true;
            continue;
        }
        let value = super::option_value(flag, &mut flags).map_err(|e| format!("{e}\n{USAGE}"))?;
        match flag.to_str() {
            Some("--revision") if revision.is_none() => {
                let id = value.to_str().ok_or("revision must be UTF-8")?;
                if id.trim() != id || id.chars().any(char::is_control) {
                    return Err("expected a nonempty one-line revision".into());
                }
                revision = Some(id);
            }
            Some("--evidence") if evidence.is_none() => evidence = Some(Path::new(value)),
            Some("--case-plan") if case_plan.is_none() => case_plan = Some(Path::new(value)),
            Some("--decisions") if decisions.is_none() => decisions = Some(Path::new(value)),
            _ => return Err(USAGE.into()),
        }
    }
    let revision = revision.ok_or(USAGE)?;
    let default_evidence = Path::new(WORKSPACE).join("evidence.tsv");
    let evidence = evidence.unwrap_or(&default_evidence);
    let current = design::load(Path::new(design_path))?;
    let previous = (before_path != design_path)
        .then(|| design::load(Path::new(before_path)))
        .transpose()?;
    let before = previous.as_deref().unwrap_or(&current);
    let plan_checksum = case_plan
        .map(|path| audit::plan_checksum(path, &current))
        .transpose()?;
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
        confirmed(before),
        confirmed(&current)
    )
    .map_err(write)?;
    let mut required = 0;
    let mut provided = 0;
    for change in inspection::compare(before, &current) {
        writeln!(out, "{}\t{}", change.kind, change.id()).map_err(write)?;
        if let Some(old) = change.before {
            show_spec(out, "before", old).map_err(write)?;
        }
        if let Some(new) = change.after {
            show_spec(out, "after", new).map_err(write)?;
        }
        let reference = decisions.get(change.id()).filter(|s| *s != "NEEDS_REVIEW");
        if change.needs_decision() {
            required += 1;
            provided += usize::from(reference.is_some());
        }
        if let Some(reference) = reference {
            writeln!(out, "  decision_ref\t{reference}").map_err(write)?;
        } else if change.needs_decision() {
            writeln!(out, "  decision_ref\tNEEDS_REVIEW").map_err(write)?;
        }
    }
    if require_decisions {
        writeln!(out, "Required decision references: {provided}/{required}").map_err(write)?;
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
        let baseline = archive.check_design(&current);
        if !matches_revision {
            writeln!(out, "REVISION_MISMATCH").map_err(write)?;
        }
        if let Err(reason) = &baseline {
            writeln!(out, "BASELINE_MISMATCH\n{reason}").map_err(write)?;
        }
        let matches_plan = match plan_checksum {
            Some(expected) if Some(&expected) != archive.plan_checksum.as_ref() => {
                let actual = archive.plan_checksum.as_deref().unwrap_or("not recorded");
                writeln!(out, "CASE_PLAN_MISMATCH\n  expected SHA-256: {expected}\n  archived SHA-256: {actual}")
                    .map_err(write)?;
                false
            }
            _ => true,
        };
        if matches_revision && baseline.is_ok() && matches_plan {
            let totals = super::report::print_report(
                &archive.report,
                Some(Path::new(design_path)),
                problems_only,
                out,
            )
            .map_err(write)?;
            return Ok(u8::from(
                !totals.complete() || (require_decisions && provided < required),
            ));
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
