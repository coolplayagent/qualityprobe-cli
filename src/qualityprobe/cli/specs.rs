//! Design and case-plan commands share the same atomic export contract.
use super::{is_value, CliResult, USAGE};
use coverage::infrastructure::{read_specs, write_export};
use coverage::{audit, design, trace};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

fn export(
    inputs: &[PathBuf],
    tsv: &str,
    flags: &[OsString],
    out: &mut impl Write,
) -> CliResult<u8> {
    match flags {
        [] => out.write_all(tsv.as_bytes())?,
        [flag, file] if flag == "--output" && is_value(file) => {
            write_export(Path::new(file), tsv, inputs)?;
        }
        _ => return Err(USAGE.into()),
    }
    Ok(0)
}

pub(super) fn cases(args: &[OsString], out: &mut impl Write) -> CliResult<u8> {
    match args {
        [op, input, flags @ ..] if op == "export" => {
            let tsv = audit::export_cases(Path::new(input))?;
            export(&[PathBuf::from(input)], &tsv, flags, out)
        }
        _ => Err(USAGE.into()),
    }
}

fn source_lock(flags: &[OsString]) -> CliResult<Option<trace::SourceLock<'_>>> {
    match flags {
        [] => Ok(None),
        [flag, path] if flag == "--write-lock" && is_value(path) => {
            Ok(Some(trace::SourceLock::Write(Path::new(path))))
        }
        [flag, path] if flag == "--check-lock" && is_value(path) => {
            Ok(Some(trace::SourceLock::Check(Path::new(path))))
        }
        _ => Err(USAGE.into()),
    }
}

pub(super) fn run(args: &[OsString], out: &mut impl Write) -> CliResult<u8> {
    match args {
        [op, input, flags @ ..] if op == "export" => {
            let design = design::load_with_inputs(Path::new(input))?;
            let tsv = design::export(&design.specs)?;
            return export(&design.inputs, &tsv, flags, out);
        }
        [op, design, specs] if op == "check" => {
            let path = std::path::absolute(specs)?;
            let specs = read_specs(&path, Some(Path::new(design)))
                .map_err(|e| format!("Specs: {}\n{e}", path.display()))?;
            writeln!(out, "Design matched: {} specifications", specs.len())?;
        }
        [op, design, root, trace, flags @ ..] if op == "trace" => {
            let lock = source_lock(flags)?;
            let specs = design::load(Path::new(design))?;
            let count = trace::check(&specs, Path::new(root), Path::new(trace), lock)?;
            writeln!(
                out,
                "Source references matched: {count} rows, {} specifications",
                specs.len()
            )?;
        }
        _ => return Err(USAGE.into()),
    }
    Ok(0)
}
