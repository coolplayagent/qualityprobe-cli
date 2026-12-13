//! Command-line input selection and rendering shared by verify, coverage and inspect.
use super::{option_value, USAGE};
use coverage::application::assess;
use coverage::domain::{Binding, Report, Status, Totals};
use coverage::infrastructure::{read_evidence, read_specs, WORKSPACE};
use coverage::{audit, design};
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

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
        for (assertion, outcome) in &entry.assertions {
            writeln!(out, "  {}\t{assertion}", outcome.name())?;
        }
    }
    Ok(totals)
}

#[derive(Default)]
struct Options<'a> {
    design: Option<&'a Path>,
    artifacts: Option<&'a Path>,
    tests: Option<&'a Path>,
    evidence: Option<&'a Path>,
    case_plan: Option<&'a Path>,
    native: Vec<PathBuf>,
    revision: Option<&'a str>,
    binding: Option<Binding>,
    problems_only: bool,
}

fn options(args: &[OsString], verify: bool) -> Result<Options<'_>, String> {
    let mut opts = Options::default();
    let mut flags = args.iter();
    while let Some(flag) = flags.next() {
        if flag == "--problems-only" && !opts.problems_only {
            opts.problems_only = true;
            continue;
        }
        let value = option_value(flag, &mut flags)?;
        match flag.to_str() {
            Some("--artifacts") if opts.artifacts.is_none() => {
                opts.artifacts = Some(Path::new(value))
            }
            Some("--design") if opts.design.is_none() => opts.design = Some(Path::new(value)),
            Some("--tests") if verify && opts.tests.is_none() => {
                opts.tests = Some(Path::new(value))
            }
            Some("--evidence") if !verify && opts.evidence.is_none() => {
                opts.evidence = Some(Path::new(value))
            }
            Some("--case-plan") if verify && opts.case_plan.is_none() => {
                opts.case_plan = Some(Path::new(value))
            }
            Some("--junit") if verify => opts.native.push(PathBuf::from(value)),
            Some("--binding") if verify && opts.binding.is_none() => {
                opts.binding = Some(Binding::parse(value.to_str().unwrap_or(""))?);
            }
            Some("--revision") if verify && opts.revision.is_none() => {
                opts.revision = Some(value.to_str().ok_or("revision must be UTF-8")?)
            }
            _ => return Err(format!("unknown or repeated option {flag:?}\n{USAGE}")),
        }
    }
    Ok(opts)
}

fn load_report(
    opts: &Options<'_>,
    verify: bool,
    work: &Path,
    specs: &Path,
    evidence: &Path,
) -> Result<Report, String> {
    let specs = read_specs(specs, opts.design)?;
    if verify {
        let default = work.join("tests");
        let legacy = Path::new("tests/qualityprobe");
        let tests = opts.tests.or_else(|| {
            if default.exists() {
                Some(default.as_path())
            } else {
                (opts.artifacts.is_none() && legacy.exists()).then_some(legacy)
            }
        });
        let published = audit::verify(
            work,
            specs,
            tests,
            &opts.native,
            opts.revision,
            opts.binding.unwrap_or_default(),
            opts.case_plan,
        )?;
        eprintln!("Run evidence: {}", published.evidence);
        Ok(published.report)
    } else if specs.first().is_some_and(|s| s.source.is_some()) {
        audit::review(specs, evidence)
    } else {
        assess(specs, read_evidence(evidence)?)
    }
}

fn locations(specs: &Path, evidence: &Path) -> Result<String, String> {
    let absolute = |path| std::path::absolute(path).map_err(|e| e.to_string());
    Ok(format!(
        "Specs: {}\nEvidence: {}",
        absolute(specs)?.display(),
        absolute(evidence)?.display()
    ))
}

/// With an explicit index, never consult the latest workspace or its exported specs.
fn replay_selected(opts: &Options<'_>, index: &Path, out: &mut impl Write) -> Result<u8, String> {
    let design = opts.design.ok_or("--evidence requires --design")?;
    let current = design::load(design)?;
    let archive =
        audit::review_archive(None, index).map_err(|e| format!("{}: {e}", index.display()))?;
    let paths = locations(&archive.directory.join("specs.tsv"), index)?;
    archive
        .check_design(&current)
        .map_err(|e| format!("{paths}\n{e}"))?;
    let totals = print_report(&archive.report, Some(design), opts.problems_only, out)
        .map_err(|e| e.to_string())?;
    eprintln!("{paths}");
    Ok(u8::from(!totals.complete()))
}

pub(super) fn run(args: &[OsString], verify: bool, out: &mut impl Write) -> Result<u8, String> {
    let (paths, flags) = match args {
        [specs, evidence, rest @ ..] if !verify && !specs.to_string_lossy().starts_with("--") => {
            (Some((PathBuf::from(specs), PathBuf::from(evidence))), rest)
        }
        _ => (None, args),
    };
    let opts = options(flags, verify)?;
    if let Some(index) = opts.evidence {
        if paths.is_some() || opts.artifacts.is_some() {
            return Err(
                "--evidence cannot be combined with --artifacts or positional TSV paths".into(),
            );
        }
        return replay_selected(&opts, index, out);
    }
    let work = opts.artifacts.unwrap_or_else(|| Path::new(WORKSPACE));
    if paths.is_some() && opts.artifacts.is_some() {
        return Err("--artifacts cannot be combined with explicit TSV paths".into());
    }
    let project_mode = paths.is_none();
    let (spec_path, evidence_path) = paths.unwrap_or_else(|| {
        // Only the default workspace may fall back to a pre-migration archive.
        let root = if !verify
            && opts.artifacts.is_none()
            && !work.join("specs.tsv").exists()
            && !work.join("evidence.tsv").exists()
            && Path::new(".ai/evidence.tsv").is_file()
        {
            Path::new(".ai")
        } else {
            work
        };
        (root.join("specs.tsv"), root.join("evidence.tsv"))
    });
    if (project_mode
        || spec_path == work.join("specs.tsv")
        || spec_path == Path::new(".ai/specs.tsv"))
        && opts.design.is_none()
    {
        return Err("--design is required in project mode".into());
    }
    let locations = locations(&spec_path, &evidence_path)?;
    let report = load_report(&opts, verify, work, &spec_path, &evidence_path)
        .map_err(|e| format!("{locations}\n{e}"))?;
    let traced = report
        .entries
        .first()
        .is_some_and(|entry| entry.spec.source.is_some());
    let totals = print_report(
        &report,
        opts.design
            .or_else(|| traced.then(|| spec_path.parent().unwrap_or(Path::new(".")))),
        opts.problems_only,
        out,
    )
    .map_err(|e| e.to_string())?;
    if opts.artifacts.is_some() {
        writeln!(out, "{locations}").map_err(|e| e.to_string())?;
    } else {
        // Keep the default report byte-for-byte portable when replayed elsewhere.
        eprintln!("{locations}");
    }
    Ok(u8::from(!totals.complete()))
}
