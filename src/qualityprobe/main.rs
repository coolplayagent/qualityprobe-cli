mod inspect;
mod report;
mod runtime;

use coverage::infrastructure::{read_specs, write_atomic, WORKSPACE};
use coverage::{audit, challenge, design, trace};
use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "\
qualityprobe-cli version | --version | -V
qualityprobe-cli capabilities [--format table|json]
qualityprobe-cli specs export DESIGN [--output FILE]
qualityprobe-cli specs check DESIGN SPECS.tsv
qualityprobe-cli specs trace DESIGN SOURCE_ROOT TRACE.tsv [--write-lock FILE | --check-lock FILE]
qualityprobe-cli cases export EVIDENCE.tsv [--output FILE]
qualityprobe-cli verify --design DESIGN [--tests PATH] [--junit XML ...] [--revision BUILD_ID] [--case-plan FILE] [--binding single|shared] [--artifacts DIR] [--problems-only]
qualityprobe-cli challenge SPEC_ID DESIGN TEST.py BEFORE_TARGET AFTER_TARGET [--preserve SPEC_ID ...] [--artifacts DIR]
qualityprobe-cli inspect BEFORE_DESIGN DESIGN --revision BUILD_ID [--evidence EVIDENCE.tsv] [--decisions DECISIONS.tsv] [--require-decisions] [--case-plan FILE] [--implementation FILE --mapping FILE [--code-root DIR]] [--problems-only]
qualityprobe-cli coverage --design DESIGN [--artifacts DIR | --evidence EVIDENCE.tsv] [--problems-only]
qualityprobe-cli coverage SPECS.tsv EVIDENCE.tsv [--design DESIGN] [--problems-only]
Exit 0: complete, 1: incomplete or failed acceptance, 2: invalid input or command error.";

fn is_value(value: &OsStr) -> bool {
    !value.is_empty() && !value.as_encoded_bytes().starts_with(b"--")
}

fn option_value<'a>(
    flag: &OsStr,
    flags: &mut std::slice::Iter<'a, OsString>,
) -> Result<&'a OsString, String> {
    flags
        .next()
        .filter(|value| is_value(value))
        .ok_or_else(|| format!("expected a value after {flag:?}"))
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
        [cmd, help]
            if (help == "--help" || help == "-h")
                && matches!(
                    cmd.to_str(),
                    Some("specs" | "cases" | "verify" | "coverage" | "challenge")
                ) =>
        {
            let prefix = format!("qualityprobe-cli {} ", cmd.to_string_lossy());
            for line in USAGE.lines().filter(|line| line.starts_with(&prefix)) {
                writeln!(out, "{line}").map_err(|e| e.to_string())?;
            }
            Ok(0)
        }
        [cmd, op, help]
            if (cmd == "specs" || cmd == "cases") && (help == "--help" || help == "-h") =>
        {
            let prefix = format!(
                "qualityprobe-cli {} {} ",
                cmd.to_string_lossy(),
                op.to_string_lossy()
            );
            let line = USAGE
                .lines()
                .find(|line| line.starts_with(&prefix))
                .ok_or(USAGE)?;
            writeln!(out, "{line}").map_err(|e| e.to_string())?;
            Ok(0)
        }
        [cmd, op, input, rest @ ..] if (cmd == "specs" || cmd == "cases") && op == "export" => {
            let tsv = if cmd == "cases" {
                audit::export_cases(Path::new(input))?
            } else {
                design::export(&design::load(Path::new(input))?)?
            };
            match rest {
                [] => out.write_all(tsv.as_bytes()).map_err(|e| e.to_string())?,
                [flag, file] if flag == "--output" && is_value(file) => {
                    let path = Path::new(file);
                    if path.exists()
                        && path.canonicalize().ok() == Path::new(input).canonicalize().ok()
                    {
                        return Err("output would overwrite the input file".into());
                    }
                    write_atomic(path, &tsv)?;
                }
                _ => return Err(USAGE.into()),
            }
            Ok(0)
        }
        [cmd, op, design, root, trace, flags @ ..] if cmd == "specs" && op == "trace" => {
            let lock = match flags {
                [] => None,
                [flag, path] if flag == "--write-lock" && is_value(path) => {
                    Some(trace::SourceLock::Write(Path::new(path)))
                }
                [flag, path] if flag == "--check-lock" && is_value(path) => {
                    Some(trace::SourceLock::Check(Path::new(path)))
                }
                _ => return Err(USAGE.into()),
            };
            let specs = design::load(Path::new(design))?;
            let count = trace::check(&specs, Path::new(root), Path::new(trace), lock)?;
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
                        if flag == "--artifacts" && artifacts.is_none() && is_value(path) =>
                    {
                        artifacts = Some(Path::new(path));
                    }
                    [flag, spec] if flag == "--preserve" && is_value(spec) => {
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
            report::run(args, cmd == "verify", out)
        }
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let mut output = io::BufWriter::new(io::stdout().lock());
    match run(&args, &mut output).and_then(|code| {
        output.flush().map_err(|e| e.to_string())?;
        Ok(code)
    }) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
