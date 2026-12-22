//! Select either a live verification, a workspace replay or a specific archived run.
use super::report::print_report;
use super::{option_value, CliResult, USAGE};
use coverage::application::assess;
use coverage::domain::{Binding, Report, Specification};
use coverage::infrastructure::{read_evidence, read_specs, WORKSPACE};
use coverage::{audit, design};
use std::ffi::OsString;
use std::io::Write;
use std::path::{absolute, Path, PathBuf};

#[derive(Default)]
struct Options<'a> {
    design: Option<&'a Path>,
    artifacts: Option<&'a Path>,
    problems_only: bool,
}

#[derive(Default)]
struct Verification<'a> {
    tests: Option<&'a Path>,
    native: Vec<PathBuf>,
    revision: Option<&'a str>,
    case_plan: Option<&'a Path>,
    binding: Option<Binding>,
}

enum Action<'a> {
    Verify(Verification<'a>),
    Replay {
        index: Option<&'a Path>,
        paths: Option<(&'a Path, &'a Path)>,
    },
}

fn parse<'a>(args: &'a [OsString], mut action: Action<'a>) -> CliResult<(Options<'a>, Action<'a>)> {
    let mut opts = Options::default();
    let mut flags = args.iter();
    while let Some(flag) = flags.next() {
        if flag == "--problems-only" && !opts.problems_only {
            opts.problems_only = true;
            continue;
        }
        let value = option_value(flag, &mut flags)?;
        match (flag.to_str(), &mut action) {
            (Some("--design"), _) if opts.design.is_none() => opts.design = Some(Path::new(value)),
            (Some("--artifacts"), _) if opts.artifacts.is_none() => {
                opts.artifacts = Some(Path::new(value));
            }
            (Some("--evidence"), Action::Replay { index, .. }) if index.is_none() => {
                *index = Some(Path::new(value));
            }
            (Some("--tests"), Action::Verify(run)) if run.tests.is_none() => {
                run.tests = Some(Path::new(value));
            }
            (Some("--case-plan"), Action::Verify(run)) if run.case_plan.is_none() => {
                run.case_plan = Some(Path::new(value));
            }
            (Some("--junit"), Action::Verify(run)) => run.native.push(PathBuf::from(value)),
            (Some("--binding"), Action::Verify(run)) if run.binding.is_none() => {
                run.binding = Some(Binding::parse(value.to_str().unwrap_or(""))?);
            }
            (Some("--revision"), Action::Verify(run)) if run.revision.is_none() => {
                run.revision = Some(value.to_str().ok_or("revision must be UTF-8")?);
            }
            _ => return Err(format!("unknown or repeated option {flag:?}\n{USAGE}").into()),
        }
    }
    Ok((opts, action))
}

impl Options<'_> {
    fn workspace(&self) -> &Path {
        self.artifacts.unwrap_or_else(|| Path::new(WORKSPACE))
    }

    fn default_tests(&self) -> Option<PathBuf> {
        let tests = self.workspace().join("tests");
        if tests.exists() {
            return Some(tests);
        }
        let legacy = Path::new("tests/qualityprobe");
        (self.artifacts.is_none() && legacy.exists()).then(|| legacy.to_owned())
    }

    fn workspace_files(&self) -> (PathBuf, PathBuf) {
        let root = self.workspace();
        (root.join("specs.tsv"), root.join("evidence.tsv"))
    }

    fn replay_files(&self) -> (PathBuf, PathBuf) {
        let (specs, evidence) = self.workspace_files();
        // Never mix the two layouts, or import a legacy run into a selected workspace.
        if self.artifacts.is_none()
            && !specs.exists()
            && !evidence.exists()
            && Path::new(".ai/evidence.tsv").is_file()
        {
            return (".ai/specs.tsv".into(), ".ai/evidence.tsv".into());
        }
        (specs, evidence)
    }
}

impl Verification<'_> {
    fn publish(self, opts: &Options, specs: Vec<Specification>) -> Result<Report, String> {
        let tests = self
            .tests
            .map(Path::to_owned)
            .or_else(|| opts.default_tests());
        let published = audit::verify(
            opts.workspace(),
            specs,
            tests.as_deref(),
            &self.native,
            self.revision,
            self.binding.unwrap_or_default(),
            self.case_plan,
        )?;
        eprintln!("Run evidence: {}", published.evidence);
        Ok(published.report)
    }
}

fn locations(specs: &Path, evidence: &Path) -> std::io::Result<String> {
    Ok(format!(
        "Specs: {}\nEvidence: {}",
        absolute(specs)?.display(),
        absolute(evidence)?.display()
    ))
}

/// An explicit index is self-contained. Do not consult the latest workspace or its specs.
fn replay_selected(opts: &Options, index: &Path, out: &mut impl Write) -> CliResult<u8> {
    let design = opts.design.ok_or("--evidence requires --design")?;
    let current = design::load(design)?;
    let archive =
        audit::review_archive(None, index).map_err(|e| format!("{}: {e}", index.display()))?;
    let paths = locations(&archive.directory.join("specs.tsv"), index)?;
    archive
        .check_design(&current)
        .map_err(|e| format!("{paths}\n{e}"))?;
    let totals = print_report(&archive.report, Some(design), opts.problems_only, out)?;
    eprintln!("{paths}");
    Ok(u8::from(!totals.complete()))
}

fn run<'a>(flags: &'a [OsString], action: Action<'a>, out: &mut impl Write) -> CliResult<u8> {
    let (opts, action) = parse(flags, action)?;
    let (specs, evidence) = match action {
        Action::Verify(_) => opts.workspace_files(),
        Action::Replay {
            index: Some(index),
            paths,
        } => {
            if paths.is_some() || opts.artifacts.is_some() {
                return Err(
                    "--evidence cannot be combined with --artifacts or positional TSV paths".into(),
                );
            }
            return replay_selected(&opts, index, out);
        }
        Action::Replay {
            paths: Some((specs, evidence)),
            ..
        } => {
            if opts.artifacts.is_some() {
                return Err("--artifacts cannot be combined with explicit TSV paths".into());
            }
            (specs.to_owned(), evidence.to_owned())
        }
        Action::Replay { .. } => opts.replay_files(),
    };
    if opts.design.is_none()
        && (specs == opts.workspace().join("specs.tsv") || specs == Path::new(".ai/specs.tsv"))
    {
        return Err("--design is required in project mode".into());
    }
    let locations = locations(&specs, &evidence)?;
    let report = read_specs(&specs, opts.design)
        .and_then(|specs| match action {
            Action::Verify(run) => run.publish(&opts, specs),
            Action::Replay { .. } if specs.first().is_some_and(|s| s.source.is_some()) => {
                audit::review(specs, &evidence)
            }
            Action::Replay { .. } => assess(specs, read_evidence(&evidence)?),
        })
        .map_err(|e| format!("{locations}\n{e}"))?;
    let source = opts.design.or_else(|| {
        report.entries.first()?.spec.source.as_ref()?;
        Some(specs.parent().unwrap_or(Path::new(".")))
    });
    let totals = print_report(&report, source, opts.problems_only, out)?;
    if opts.artifacts.is_some() {
        writeln!(out, "{locations}")?;
    } else {
        // Keep default reports portable when replayed elsewhere.
        eprintln!("{locations}");
    }
    Ok(u8::from(!totals.complete()))
}

pub(super) fn verify(args: &[OsString], out: &mut impl Write) -> CliResult<u8> {
    run(args, Action::Verify(Verification::default()), out)
}

pub(super) fn replay(args: &[OsString], out: &mut impl Write) -> CliResult<u8> {
    let (paths, flags) = match args {
        [specs, evidence, rest @ ..] if !specs.as_encoded_bytes().starts_with(b"--") => {
            (Some((Path::new(specs), Path::new(evidence))), rest)
        }
        _ => (None, args),
    };
    run(flags, Action::Replay { index: None, paths }, out)
}
