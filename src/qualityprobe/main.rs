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
qualityprobe-cli --version | -V
qualityprobe-cli capabilities [--format table|json]
qualityprobe-cli specs export DESIGN [--output FILE]
qualityprobe-cli specs check DESIGN SPECS.tsv
qualityprobe-cli verify --design DESIGN [--tests PATH] [--junit XML ... --revision BUILD_ID] [--binding single|shared]
qualityprobe-cli challenge SPEC_ID DESIGN TEST.py BEFORE_TARGET AFTER_TARGET
qualityprobe-cli coverage --design DESIGN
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

fn run(args: &[OsString], out: &mut impl Write) -> Result<u8, String> {
    match args {
        [flag] if flag == "--version" || flag == "-V" => {
            writeln!(out, "qualityprobe-cli {}", runtime::VERSION).map_err(|e| e.to_string())?;
            Ok(0)
        }
        [cmd, rest @ ..] if cmd == "capabilities" => runtime::capabilities(rest, out),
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
        [cmd, op, design, specs] if cmd == "specs" && op == "check" => {
            let specs = read_specs(Path::new(specs), Some(Path::new(design)))?;
            writeln!(out, "Design matched: {} specifications", specs.len())
                .map_err(|e| e.to_string())?;
            Ok(0)
        }
        [cmd, id, design, test, before, after] if cmd == "challenge" => {
            let id = id.to_str().ok_or("specification ID must be UTF-8")?;
            let pair = challenge::run(
                design::load(Path::new(design))?,
                id,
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
            for (phase, entry) in [("before", &pair.before), ("after", &pair.after)] {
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
            Ok(u8::from(!distinguished))
        }
        [cmd, args @ ..] if cmd == "verify" || cmd == "coverage" => {
            let verify = cmd == "verify";
            let work = Path::new(WORKSPACE);
            let (spec_path, evidence_path, flags) = match args {
                [specs, evidence, rest @ ..]
                    if !verify && !specs.to_string_lossy().starts_with("--") =>
                {
                    (PathBuf::from(specs), PathBuf::from(evidence), rest)
                }
                _ => {
                    // Read an old workspace as a pair. Never mix its pointer with a new baseline.
                    let root = if !verify
                        && !work.join("specs.tsv").exists()
                        && !work.join("evidence.tsv").exists()
                        && Path::new(".ai/evidence.tsv").is_file()
                    {
                        Path::new(".ai")
                    } else {
                        work
                    };
                    (root.join("specs.tsv"), root.join("evidence.tsv"), args)
                }
            };
            let opts = options(flags, verify)?;
            if (verify
                || spec_path == work.join("specs.tsv")
                || spec_path == Path::new(".ai/specs.tsv"))
                && opts.design.is_none()
            {
                return Err("--design is required in project mode".into());
            }
            let specs = read_specs(&spec_path, opts.design)?;
            let traced = specs.first().is_some_and(|s| s.source.is_some());
            let report = if verify {
                let default = work.join("tests");
                let tests = opts.tests.or_else(|| {
                    [default.as_path(), Path::new("tests/qualityprobe")]
                        .into_iter()
                        .find(|p| p.exists())
                });
                audit::verify(
                    specs,
                    tests,
                    &opts.native,
                    opts.revision,
                    opts.binding.unwrap_or_default(),
                )?
            } else if traced {
                audit::review(specs, &evidence_path)?
            } else {
                assess(specs, read_evidence(&evidence_path)?)?
            };
            print_report(
                &report,
                opts.design
                    .or_else(|| traced.then(|| spec_path.parent().unwrap_or(Path::new(".")))),
                out,
            )
            .map_err(|e| e.to_string())?;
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
