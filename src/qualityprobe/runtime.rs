//! Offline discovery of features compiled into this executable.
use serde_json::json;
use std::env::consts::{ARCH, OS};
use std::ffi::OsString;
use std::io::Write;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const USAGE: &str = "qualityprobe-cli capabilities [--format table|json]";
const FEATURES: &[(&str, &str)] = &[
    (
        "runtime.capabilities.v1",
        "Discover the CLI version, platform and capabilities",
    ),
    (
        "runtime.version.v1",
        "Print the CLI version with the version subcommand",
    ),
    (
        "specs.trace.v1",
        "Check source quotes and specification references",
    ),
    (
        "specs.trace-lock.v1",
        "Pin and recheck reviewed source documents, trace and design",
    ),
    ("specs.export.v1", "Export a design baseline to TSV"),
    (
        "specs.check.v1",
        "Check exported specifications against the design",
    ),
    (
        "verify.pytest.v1",
        "Collect acceptance evidence with pytest",
    ),
    (
        "cases.plan.v1",
        "Export, verify and inspect required case bindings",
    ),
    ("verify.junit.v1", "Import native JUnit evidence"),
    (
        "verify.run-evidence.v1",
        "Report this run's fixed evidence index relative to the artifact directory",
    ),
    (
        "verify.binding.single.v1",
        "Bind each named result to one specification",
    ),
    (
        "verify.binding.shared.v1",
        "Apply a named result to every specification it binds",
    ),
    (
        "workspace.artifacts.v1",
        "Select a separate artifact directory for each design",
    ),
    (
        "report.problems-only.v1",
        "Omit passing details while preserving counts, changes and evidence",
    ),
    (
        "inspect.require-decisions.v1",
        "Require decision references when confirmed specifications change or disappear",
    ),
    (
        "inspect.implementation.v1",
        "Check implementation observations against confirmed and pending design requirements",
    ),
    ("coverage.replay.v1", "Replay an archived acceptance run"),
    (
        "coverage.evidence.v1",
        "Replay an explicit evidence index against the supplied design",
    ),
    (
        "inspect.baseline.v1",
        "Compare design baselines and inspect evidence for a target build",
    ),
    (
        "coverage.legacy-tsv.v1",
        "Report coverage from legacy TSV evidence",
    ),
    (
        "challenge.v1",
        "Compare two targets with the same frozen test",
    ),
    (
        "challenge.preserve.v1",
        "Verify retained specifications on both challenge targets",
    ),
];

pub fn capabilities(args: &[OsString], out: &mut impl Write) -> Result<u8, String> {
    let format = match args {
        [] => "table",
        [help] if help == "--help" || help == "-h" => {
            writeln!(out, "{USAGE}").map_err(|e| e.to_string())?;
            return Ok(0);
        }
        [flag, format] if flag == "--format" => format.to_str().unwrap_or(""),
        _ => return Err(USAGE.into()),
    };
    match format {
        "table" => {
            writeln!(
                out,
                "qualityprobe-cli {VERSION} ({OS}/{ARCH})\nCapability | Description"
            )
            .map_err(|e| e.to_string())?;
            for (id, description) in FEATURES {
                writeln!(out, "{id} | {description}").map_err(|e| e.to_string())?;
            }
        }
        "json" => {
            let report = json!({
                "schema_version": 1,
                "cli_version": VERSION,
                "platform": { "os": OS, "architecture": ARCH },
                "capabilities": FEATURES.iter().map(|(id, _)| id).collect::<Vec<_>>(),
            });
            writeln!(out, "{report:#}").map_err(|e| e.to_string())?;
        }
        _ => return Err(format!("expected --format table or json\n{USAGE}")),
    }
    Ok(0)
}
