//! Invoke the embedded collector in the consumer's Python environment.
use super::contents;
use crate::domain::Entry;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

// Keep the embedded Python modules off the command line (notably the Windows
// process argument limit). The transient import directory is private to this run.
fn collector(dir: &Path, recheck: Option<&Entry>) -> std::io::Result<tempfile::TempDir> {
    let scripts = tempfile::Builder::new()
        .prefix("collector-")
        .tempdir_in(dir)?;
    // Hypothesis mines constants from local product modules for generation.
    // Classify our helper modules as tests so they don't change its inputs.
    let tests = scripts.path().join("tests");
    fs::create_dir(&tests)?;
    fs::write(tests.join("__main__.py"), include_str!("pytest_runner.py"))?;
    fs::write(
        tests.join("probe_properties.py"),
        include_str!("probe_properties.py"),
    )?;
    let mut examples = String::new();
    for property in recheck.into_iter().flat_map(|entry| &entry.properties) {
        for example in &property.counterexamples {
            if let Some(arguments) = &example.arguments {
                // Both fields were validated as single-line, control-free strings.
                examples.push_str(&property.name);
                examples.push('\t');
                examples.push_str(arguments);
                examples.push('\n');
            }
        }
    }
    fs::write(tests.join("recheck.tsv"), examples)?;
    Ok(scripts)
}

pub(crate) fn run(
    tests: &Path,
    dir: &Path,
    artifacts: &Path,
    revision: &str,
    target: Option<&Path>,
    recheck: Option<&Entry>,
) -> Result<(), String> {
    if !tests.is_file() && !tests.is_dir() {
        return Err(format!(
            "expected a Python test directory or file: {}",
            tests.display()
        ));
    }
    let python = std::env::var_os("QUALITYPROBE_PYTHON").unwrap_or_else(|| {
        if cfg!(windows) {
            "python".into()
        } else {
            "python3".into()
        }
    });
    let scripts = collector(dir, recheck).map_err(|e| e.to_string())?;
    let log = dir.join("pytest.log");
    let out = fs::File::create(&log).map_err(|e| e.to_string())?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    let mut command = Command::new(&python);
    if let Some(path) = target {
        command.env("QUALITYPROBE_TARGET", path);
    }
    let status = command
        .arg("-c")
        .arg("import runpy, sys; runpy.run_path(sys.argv.pop(1), run_name='__main__')")
        .arg(scripts.path().join("tests"))
        .arg(tests)
        .arg(dir)
        .arg(revision)
        .env(
            "HYPOTHESIS_STORAGE_DIRECTORY",
            std::path::absolute(artifacts.join("cache/hypothesis")).map_err(|e| e.to_string())?,
        )
        .env_remove("PYTEST_ADDOPTS")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .stdout(Stdio::from(out))
        .stderr(Stdio::from(err))
        .status()
        .map_err(|e| format!("could not start {python:?}: {e}"))?;
    if !status.success() {
        let output = contents(&log)?;
        return Err(format!(
            "pytest collection or execution failed ({status})\n{output}"
        ));
    }
    Ok(())
}
