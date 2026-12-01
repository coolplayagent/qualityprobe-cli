use coverage::application::assess;
use coverage::domain::{Outcome, Report, Status};
use coverage::infrastructure::{read_evidence, read_specs};
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "Usage: qualityprobe-cli coverage SPECS.tsv EVIDENCE.tsv\nExit 0: covered; 1: missing or failing evidence; 2: invalid input or command error.";

fn print_report(report: &Report, out: &mut impl Write) -> io::Result<()> {
    writeln!(
        out,
        "Coverage: {}/{}",
        report.covered(),
        report.entries.len()
    )?;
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
        for (assertion, outcome) in &entry.assertions {
            let result = match outcome {
                Outcome::Pass => "pass",
                Outcome::Fail => "fail",
            };
            writeln!(out, "  {result}\t{assertion}")?;
        }
    }
    out.flush()
}

fn run(args: &[OsString]) -> Result<u8, String> {
    match args {
        [help] if help == "--help" || help == "-h" => {
            println!("{USAGE}");
            Ok(0)
        }
        [command, specs, evidence] if command == "coverage" => {
            let report = assess(
                read_specs(Path::new(specs))?,
                read_evidence(Path::new(evidence))?,
            )?;
            print_report(&report, &mut io::stdout().lock()).map_err(|error| error.to_string())?;
            Ok(u8::from(report.covered() < report.entries.len()))
        }
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match run(&args) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
