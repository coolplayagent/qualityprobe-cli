//! Command dispatch and the shared command-line syntax.
mod acceptance;
mod challenge;
mod inspect;
mod report;
mod runtime;
mod specs;

use std::ffi::{OsStr, OsString};
use std::io::Write;

pub(super) type CliResult<T> = Result<T, Box<dyn std::error::Error>>;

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

fn is_help(arg: &OsStr) -> bool {
    arg == "--help" || arg == "-h"
}

/// Subcommand help and usage errors share the same option list.
fn usage_lines(command: &str) -> impl Iterator<Item = &'static str> {
    let prefix = format!("qualityprobe-cli {command} ");
    USAGE.lines().filter(move |line| line.starts_with(&prefix))
}

fn usage(command: &str) -> &'static str {
    usage_lines(command).next().unwrap_or(USAGE)
}

pub(super) fn run(args: &[OsString], out: &mut impl Write) -> CliResult<u8> {
    let [command, rest @ ..] = args else {
        return Err(USAGE.into());
    };
    let command = command.to_str().ok_or(USAGE)?;
    match (command, rest) {
        ("--help" | "-h", []) => writeln!(out, "{USAGE}")?,
        ("version" | "--version" | "-V", []) => {
            writeln!(out, "qualityprobe-cli {}", runtime::VERSION)?;
        }
        ("version", [flag]) if is_help(flag) => writeln!(out, "qualityprobe-cli version")?,
        (
            "specs" | "cases" | "capabilities" | "verify" | "challenge" | "inspect" | "coverage",
            [flag],
        ) if is_help(flag) => {
            for line in usage_lines(command) {
                writeln!(out, "{line}")?;
            }
        }
        ("specs" | "cases", [operation, flag]) if is_help(flag) => {
            let topic = format!("{command} {}", operation.to_string_lossy());
            writeln!(out, "{}", usage_lines(&topic).next().ok_or(USAGE)?)?;
        }
        ("capabilities", _) => return runtime::capabilities(rest, out),
        ("specs", _) => return specs::run(rest, out),
        ("cases", _) => return specs::cases(rest, out),
        ("challenge", _) => return challenge::run(rest, out),
        ("inspect", _) => return inspect::run(rest, out),
        ("verify", _) => return acceptance::verify(rest, out),
        ("coverage", _) => return acceptance::replay(rest, out),
        _ => return Err(USAGE.into()),
    }
    Ok(0)
}
