use coverage::application::assess;
use coverage::domain::{Report, Status};
use coverage::infrastructure::{bazel, read_evidence, read_plan, read_specs, write_atomic};
use coverage::{audit, design};
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "\
qualityprobe-cli specs export DESIGN [--output FILE]
qualityprobe-cli verify --design DESIGN     (project .ai/ workspace)
qualityprobe-cli coverage --design DESIGN   (project .ai/ workspace)
qualityprobe-cli specs check DESIGN SPECS.tsv
qualityprobe-cli verify SPECS.tsv PLAN.tsv [--design DESIGN] [--run-dir NEW_DIR]
qualityprobe-cli coverage SPECS.tsv EVIDENCE.tsv [--design DESIGN] [--plan PLAN.tsv]
Exit 0: complete, 1: missing or failing tests, 2: invalid input or command error.";

fn print_report(report: &Report, source: Option<&Path>, out: &mut impl Write) -> io::Result<()> {
    writeln!(
        out,
        "Coverage: {}/{}",
        report.covered(),
        report.entries.len()
    )?;
    match source {
        Some(path) => writeln!(out, "Design: {}", path.display())?,
        None => writeln!(out, "Input: legacy TSV (self-reported evidence)")?,
    }
    for entry in &report.entries {
        let status = match entry.status() {
            Status::Pass => "PASS",
            Status::Fail => "FAIL",
            Status::Missing => "MISSING",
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
    plan: Option<&'a Path>,
    run_dir: Option<&'a Path>,
}

fn options(args: &[OsString], verify: bool) -> Result<Options<'_>, String> {
    let mut opts = Options::default();
    let mut pairs = args.chunks_exact(2);
    for pair in &mut pairs {
        let slot = match pair[0].to_str() {
            Some("--design") => &mut opts.design,
            Some("--run-dir") if verify => &mut opts.run_dir,
            Some("--plan") if !verify => &mut opts.plan,
            _ => return Err(format!("unknown option {:?}\n{USAGE}", pair[0])),
        };
        if pair[1].is_empty() || slot.replace(Path::new(&pair[1])).is_some() {
            return Err(format!("invalid or repeated option {:?}", pair[0]));
        }
    }
    if !pairs.remainder().is_empty() {
        return Err("option requires a path".into());
    }
    Ok(opts)
}

fn run(args: &[OsString], out: &mut impl Write) -> Result<u8, String> {
    match args {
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
        [cmd, args @ ..] if cmd == "verify" || cmd == "coverage" => {
            let verify = cmd == "verify";
            let project = Path::new(".ai");
            let (spec_path, input, opts, project_mode) = match args {
                [flag, design] if flag == "--design" => (
                    project.join("specs.tsv"),
                    project.join(if verify { "plan.tsv" } else { "evidence.tsv" }),
                    Options {
                        design: Some(Path::new(design)),
                        ..Options::default()
                    },
                    true,
                ),
                [specs, data, rest @ ..] => (
                    Path::new(specs).to_owned(),
                    Path::new(data).to_owned(),
                    options(rest, verify)?,
                    false,
                ),
                _ => return Err(USAGE.into()),
            };
            let specs = read_specs(&spec_path, opts.design)?;
            let traced = specs.first().is_some_and(|s| s.source.is_some());
            let parent = spec_path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            let design_root = traced.then_some(opts.design.unwrap_or(parent));
            let input = input.as_path();
            let report = if verify {
                let executable =
                    std::env::var_os("QUALITYPROBE_BAZEL").unwrap_or_else(|| "bazel".into());
                let destination = if project_mode {
                    Some(audit::Destination::Project(project))
                } else {
                    opts.run_dir.map(audit::Destination::NewRun)
                };
                audit::verify(specs, read_plan(input)?, destination, |case| {
                    bazel::run(&executable, case)
                })?
            } else if traced {
                let default = input.with_file_name("plan.tsv");
                audit::review(specs, read_plan(opts.plan.unwrap_or(&default))?, input)?
            } else {
                if opts.plan.is_some() {
                    return Err("--plan requires source-bound specifications".into());
                }
                assess(specs, read_evidence(input)?)?
            };
            print_report(&report, design_root, out).map_err(|e| e.to_string())?;
            Ok(u8::from(report.covered() < report.entries.len()))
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
