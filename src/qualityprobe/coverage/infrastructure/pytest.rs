//! Invoke the embedded collector in the consumer's Python environment.
use super::contents;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

const PYTEST: &str = include_str!("pytest_runner.py");

pub(crate) fn run(
    tests: &Path,
    dir: &Path,
    artifacts: &Path,
    revision: &str,
    target: Option<&Path>,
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
    let log = dir.join("pytest.log");
    let out = fs::File::create(&log).map_err(|e| e.to_string())?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    let mut command = Command::new(&python);
    if let Some(path) = target {
        command.env("QUALITYPROBE_TARGET", path);
    }
    let status = command
        .arg("-c")
        .arg(PYTEST)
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
