mod cli;

use std::io::{self, Write};
use std::process::ExitCode;

fn run() -> cli::CliResult<u8> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let mut output = io::BufWriter::new(io::stdout().lock());
    let code = cli::run(&args, &mut output)?;
    output.flush()?;
    Ok(code)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
