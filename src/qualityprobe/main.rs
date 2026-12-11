mod inspect;
mod runtime;

use coverage::application::assess;
use coverage::domain::{Binding, Report, Status};
use coverage::infrastructure::{read_evidence, read_specs, write_atomic, WORKSPACE};
use coverage::{audit, challenge, design};
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
qualityprobe-cli version | --version | -V
qualityprobe-cli capabilities [--format table|json]
qualityprobe-cli specs export DESIGN [--output FILE]
qualityprobe-cli specs check DESIGN SPECS.tsv
qualityprobe-cli specs trace DESIGN SOURCE_ROOT TRACE.tsv
qualityprobe-cli verify --design DESIGN [--tests PATH] [--junit XML ... --revision BUILD_ID] [--binding single|shared] [--artifacts DIR]
qualityprobe-cli challenge SPEC_ID DESIGN TEST.py BEFORE_TARGET AFTER_TARGET [--preserve SPEC_ID ...] [--artifacts DIR]
qualityprobe-cli inspect BEFORE_DESIGN DESIGN --revision BUILD_ID [--evidence EVIDENCE.tsv] [--decisions DECISIONS.tsv]
qualityprobe-cli coverage --design DESIGN [--artifacts DIR]
qualityprobe-cli coverage SPECS.tsv EVIDENCE.tsv [--design DESIGN]
Exit 0: complete, 1: missing or failing tests, 2: invalid input or command error.";

fn print_report(report: &Report, source: Option<&Path>, out: &mut impl Write) -> io::Result<()> {
    writeln!(out, "Coverage: {}/{}", report.covered(), report.confirmed())?;
    writeln!(out, "Reach: {}/{}", report.reached(), report.confirmed())?;
    match source {
        Some(path) => writeln!(out, "Design: {}", path.display())?,
        None => writeln!(out, "Input: legacy TSV (self-reported evidence)")?,
    }
    if let Some(binding) = report.binding {
        writeln!(out, "Binding: {}", binding.name())?;
    }
    for entry in &report.entries {
        let status = if entry.pending() {
            "PENDING"
        } else {
            match entry.status() {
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
        for (assertion, outcome) in &entry.assertions {
            writeln!(out, "  {}\t{assertion}", outcome.name())?;
        }
    }
    out.flush()
}

#[derive(Default)]
struct Options<'a> {
    design: Option<&'a Path>,
    artifacts: Option<&'a Path>,
    tests: Option<&'a Path>,
    native: Vec<PathBuf>,
    revision: Option<&'a str>,
    binding: Option<Binding>,
}

fn options(args: &[OsString], verify: bool) -> Result<Options<'_>, String> {
    let mut opts = Options::default();
    for pair in args.chunks(2) {
        let [flag, value] = pair else {
            return Err("option requires a value".into());
        };
        if value.is_empty() {
            return Err("empty option value".into());
        }
        match flag.to_str() {
            Some("--artifacts") if opts.artifacts.is_none() => {
                opts.artifacts = Some(Path::new(value))
            }
            Some("--design") if opts.design.is_none() => opts.design = Some(Path::new(value)),
            Some("--tests") if verify && opts.tests.is_none() => {
                opts.tests = Some(Path::new(value))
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
        audit::verify(
            work,
            specs,
            tests,
            &opts.native,
            opts.revision,
            opts.binding.unwrap_or_default(),
        )
    } else if specs.first().is_some_and(|s| s.source.is_some()) {
        audit::review(specs, evidence)
    } else {
        assess(specs, read_evidence(evidence)?)
    }
}

fn run(args: &[OsString], out: &mut impl Write) -> Result<u8, String> {
    match args {
        [arg] if arg == "version" || arg == "--version" || arg == "-V" => {
            writeln!(out, "qualityprobe-cli {}", runtime::VERSION).map_err(|e| e.to_string())?;
            Ok(0)
        }
        [cmd, help] if cmd == "version" && (help == "--help" || help == "-h") => {
            writeln!(out, "qualityprobe-cli version").map_err(|e| e.to_string())?;
            Ok(0)
        }
        [cmd, rest @ ..] if cmd == "capabilities" => runtime::capabilities(rest, out),
        [cmd, rest @ ..] if cmd == "inspect" => inspect::run(rest, out),
        [help] if help == "--help" || help == "-h" => {
            writeln!(out, "{USAGE}").map_err(|e| e.to_string())?;
            Ok(0)
        }
        [cmd, op, design, rest @ ..] if cmd == "specs" && op == "export" => {
            let tsv = design::export(&design::load(Path::new(design))?)?;
            match rest {
                [] => out.write_all(tsv.as_bytes()).map_err(|e| e.to_string())?,
                [flag, file] if flag == "--output" => write_atomic(Path::new(file), &tsv)?,
                _ => return Err(USAGE.into()),
            }
            Ok(0)
        }
        [cmd, op, design, root, trace] if cmd == "specs" && op == "trace" => {
            let specs = design::load(Path::new(design))?;
            let count = coverage::trace::check(&specs, Path::new(root), Path::new(trace))?;
            writeln!(
                out,
                "Source references matched: {count} rows, {} specifications",
                specs.len()
            )
            .map_err(|e| e.to_string())?;
            Ok(0)
        }
        [cmd, op, design, specs] if cmd == "specs" && op == "check" => {
            let path = std::path::absolute(specs).map_err(|e| e.to_string())?;
            let specs = read_specs(&path, Some(Path::new(design)))
                .map_err(|e| format!("Specs: {}\n{e}", path.display()))?;
            writeln!(out, "Design matched: {} specifications", specs.len())
                .map_err(|e| e.to_string())?;
            Ok(0)
        }
        [cmd, id, design, test, before, after, rest @ ..] if cmd == "challenge" => {
            let mut artifacts = None;
            let mut preserve = Vec::new();
            for pair in rest.chunks(2) {
                match pair {
                    [flag, path]
                        if flag == "--artifacts" && artifacts.is_none() && !path.is_empty() =>
                    {
                        artifacts = Some(Path::new(path));
                    }
                    [flag, spec] if flag == "--preserve" && !spec.is_empty() => {
                        preserve.push(spec.to_str().ok_or("specification ID must be UTF-8")?);
                    }
                    _ => return Err(USAGE.into()),
                }
            }
            let id = id.to_str().ok_or("specification ID must be UTF-8")?;
            let pair = challenge::run(
                artifacts.unwrap_or_else(|| Path::new(WORKSPACE)),
                design::load(Path::new(design))?,
                id,
                &preserve,
                Path::new(test),
                Path::new(before),
                Path::new(after),
            )?;
            let distinguished = pair.distinguished();
            writeln!(
                out,
                "{}\t{id}",
                if distinguished {
                    "DISTINGUISHED"
                } else {
                    "NOT_DISTINGUISHED"
                }
            )
            .map_err(|e| e.to_string())?;
            let (changed_before, changed_after) = pair.target();
            for (phase, entry) in [("before", changed_before), ("after", changed_after)] {
                writeln!(
                    out,
                    "{phase}\t{:?}\t{}",
                    entry.status(),
                    pair.directory.join(phase).display()
                )
                .map_err(|e| e.to_string())?;
                for (case, outcome) in &entry.assertions {
                    writeln!(out, "  {}\t{case}", outcome.name()).map_err(|e| e.to_string())?;
                }
            }
            let mut success = distinguished;
            for (before, after, passed) in pair.preserved() {
                writeln!(
                    out,
                    "{}\t{}\tbefore={:?}\tafter={:?}",
                    if passed { "PRESERVED" } else { "NOT_PRESERVED" },
                    before.spec.id,
                    before.status(),
                    after.status()
                )
                .map_err(|e| e.to_string())?;
                if !passed {
                    for (phase, entry) in [("before", before), ("after", after)] {
                        for (case, outcome) in &entry.assertions {
                            writeln!(out, "  {phase}\t{}\t{case}", outcome.name())
                                .map_err(|e| e.to_string())?;
                        }
                    }
                }
                success &= passed;
            }
            Ok(u8::from(!success))
        }
        [cmd, args @ ..] if cmd == "verify" || cmd == "coverage" => {
            let verify = cmd == "verify";
            let (paths, flags) = match args {
                [specs, evidence, rest @ ..]
                    if !verify && !specs.to_string_lossy().starts_with("--") =>
                {
                    (Some((PathBuf::from(specs), PathBuf::from(evidence))), rest)
                }
                _ => (None, args),
            };
            let opts = options(flags, verify)?;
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
            let specs_location = std::path::absolute(&spec_path).map_err(|e| e.to_string())?;
            let evidence_location =
                std::path::absolute(&evidence_path).map_err(|e| e.to_string())?;
            let locations = format!(
                "Specs: {}\nEvidence: {}",
                specs_location.display(),
                evidence_location.display()
            );
            let report = load_report(&opts, verify, work, &spec_path, &evidence_path)
                .map_err(|e| format!("{locations}\n{e}"))?;
            let traced = report
                .entries
                .first()
                .is_some_and(|entry| entry.spec.source.is_some());
            print_report(
                &report,
                opts.design
                    .or_else(|| traced.then(|| spec_path.parent().unwrap_or(Path::new(".")))),
                out,
            )
            .map_err(|e| e.to_string())?;
            if opts.artifacts.is_some() {
                writeln!(out, "{locations}").map_err(|e| e.to_string())?;
            } else {
                // Keep the default report byte-for-byte portable when replayed elsewhere.
                eprintln!("{locations}");
            }
            Ok(u8::from(
                report.confirmed() == 0 || report.covered() < report.confirmed(),
            ))
        }
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match run(&args, &mut io::stdout().lock()) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
