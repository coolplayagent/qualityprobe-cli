//! Publish a run only after its archived inputs reproduce the live verdict.
use crate::application::assess;
use crate::design;
use crate::domain::{Binding, Report, Specification};
use crate::infrastructure::{contents, rows, write_atomic};
use crate::junit;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

const INDEX: &str = "run\tsources_sha256";
const SOURCES: &str = "file\tsha256";
const PYTEST: &str = include_str!("pytest_runner.py");

pub(crate) fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn record(
    dir: &Path,
    name: &str,
    bytes: &[u8],
    files: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    fs::write(dir.join(name), bytes).map_err(|e| format!("{name}: {e}"))?;
    files.insert(name.into(), digest(bytes));
    Ok(())
}

fn run_python(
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

pub fn verify(
    artifacts: &Path,
    specs: Vec<Specification>,
    tests: Option<&Path>,
    native: &[PathBuf],
    revision: Option<&str>,
    binding: Binding,
) -> Result<Report, String> {
    if !native.is_empty() && revision.is_none() {
        return Err(
            "--junit requires --revision with the build ID of the implementation under test".into(),
        );
    }
    let runs = artifacts.join("runs");
    fs::create_dir_all(&runs).map_err(|e| e.to_string())?;
    let temp = tempfile::Builder::new()
        .prefix("run-")
        .tempdir_in(&runs)
        .map_err(|e| e.to_string())?;
    let dir = temp.path();
    let run = dir.file_name().unwrap().to_str().unwrap();
    let revision = revision.unwrap_or(run);
    let inputs = RunInputs {
        artifacts,
        tests,
        native,
        revision,
        binding,
        target: None,
    };
    let (report, seal) = capture(specs, dir, &inputs)?;
    let index = format!("{INDEX}\nruns/{run}\t{seal}\n");
    let _archived = temp.keep();
    write_atomic(&artifacts.join("evidence.tsv"), &index)?;
    Ok(report)
}

pub(crate) struct RunInputs<'a> {
    pub artifacts: &'a Path,
    pub tests: Option<&'a Path>,
    pub native: &'a [PathBuf],
    pub revision: &'a str,
    pub binding: Binding,
    pub target: Option<&'a Path>,
}

pub(crate) fn capture(
    specs: Vec<Specification>,
    dir: &Path,
    inputs: &RunInputs<'_>,
) -> Result<(Report, String), String> {
    let revision = inputs.revision;
    if revision.trim() != revision || revision.is_empty() || revision.chars().any(char::is_control)
    {
        return Err("expected a nonempty one-line revision".into());
    }
    let mut files = BTreeMap::new();
    record(
        dir,
        "binding.txt",
        inputs.binding.name().as_bytes(),
        &mut files,
    )?;
    record(dir, "revision.txt", revision.as_bytes(), &mut files)?;
    record(
        dir,
        "specs.tsv",
        design::export(&specs)?.as_bytes(),
        &mut files,
    )?;
    for (i, path) in inputs.native.iter().enumerate() {
        let xml = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        record(dir, &format!("native-{i}.xml"), &xml, &mut files)?;
    }
    if let Some(path) = inputs.tests {
        if inputs.target.is_some() {
            let frozen = fs::read(path).map_err(|e| e.to_string())?;
            record(dir, "witness-test.py", &frozen, &mut files)?;
        }
        run_python(path, dir, inputs.artifacts, revision, inputs.target)?;
        for name in ["pytest.xml", "pytest.log"] {
            let bytes = fs::read(dir.join(name)).map_err(|e| format!("{name}: {e}"))?;
            files.insert(name.into(), digest(&bytes));
        }
    }
    let mut sources = format!("{SOURCES}\n");
    for (name, checksum) in files {
        sources.push_str(&format!("{name}\t{checksum}\n"));
    }
    write_atomic(&dir.join("sources.tsv"), &sources)?;
    let seal = digest(sources.as_bytes());
    let archive = replay(Some(specs), dir, &seal)?;
    write_atomic(&dir.join("evidence.tsv"), &format!("{INDEX}\n.\t{seal}\n"))?;
    Ok((archive.report, seal))
}

pub struct ArchivedRun {
    pub directory: PathBuf,
    pub revision: String,
    pub report: Report,
}

fn replay(
    expected: Option<Vec<Specification>>,
    dir: &Path,
    seal: &str,
) -> Result<ArchivedRun, String> {
    let path = dir.join("sources.tsv");
    let sources = contents(&path)?;
    if digest(sources.as_bytes()) != seal {
        return Err("run source inventory checksum mismatch".into());
    }
    let mut files = BTreeMap::new();
    for (name, hash) in rows(&path, &sources, Some(SOURCES), |[name, hash]| {
        Ok((name.to_owned(), hash.to_owned()))
    })? {
        if Path::new(&name).components().count() != 1
            || !matches!(
                Path::new(&name).components().next(),
                Some(Component::Normal(_))
            )
        {
            return Err("invalid run source path".into());
        }
        let bytes = fs::read(dir.join(&name)).map_err(|e| format!("{name}: {e}"))?;
        if digest(&bytes) != hash {
            return Err(format!("{name}: run source checksum mismatch"));
        }
        if files.insert(name, bytes).is_some() {
            return Err("duplicate run source".into());
        }
    }
    let snapshot = files
        .remove("specs.tsv")
        .ok_or("missing archived specifications")?;
    let specs = match expected {
        Some(specs) if snapshot == design::export(&specs)?.as_bytes() => specs,
        Some(_) => {
            return Err("archived specifications differ from the current design baseline".into())
        }
        None => rows(
            &dir.join("specs.tsv"),
            std::str::from_utf8(&snapshot).map_err(|e| e.to_string())?,
            Some(design::SPEC_HEADER),
            |f| Ok(design::from_fields(f)),
        )?,
    };
    let revision = files.remove("revision.txt").ok_or("missing run revision")?;
    let revision = std::str::from_utf8(&revision).map_err(|e| e.to_string())?;
    let recorded_binding = match files.remove("binding.txt") {
        Some(bytes) => Some(Binding::parse(
            std::str::from_utf8(&bytes).map_err(|e| e.to_string())?,
        )?),
        None => None,
    };
    let binding = recorded_binding.unwrap_or(Binding::Shared);
    if files.remove("pytest.log").is_some() != files.contains_key("pytest.xml") {
        return Err("incomplete pytest evidence".into());
    }
    if files.remove("witness-test.py").is_some() && !files.contains_key("pytest.xml") {
        return Err("missing execution evidence for archived witness test".into());
    }
    let mut evidence = Vec::new();
    for (name, raw) in files {
        if name != "pytest.xml" && !(name.starts_with("native-") && name.ends_with(".xml")) {
            return Err(format!("unexpected run source {name}"));
        }
        let xml = std::str::from_utf8(&raw).map_err(|e| e.to_string())?;
        evidence.extend(
            junit::evidence(xml, revision, &name, binding).map_err(|e| format!("{name}: {e}"))?,
        );
    }
    let mut report = assess(specs, evidence)?;
    report.binding = recorded_binding;
    if let Some(entry) = report
        .entries
        .iter()
        .find(|e| e.pending() && !e.assertions.is_empty())
    {
        return Err(format!("evidence bound to pending spec {}", entry.spec.id));
    }
    Ok(ArchivedRun {
        directory: dir.to_owned(),
        revision: revision.to_owned(),
        report,
    })
}

pub fn review(specs: Vec<Specification>, evidence: &Path) -> Result<Report, String> {
    Ok(review_archive(Some(specs), evidence)?.report)
}

pub fn review_archive(
    specs: Option<Vec<Specification>>,
    evidence: &Path,
) -> Result<ArchivedRun, String> {
    let entries = rows(evidence, &contents(evidence)?, Some(INDEX), |[run, seal]| {
        Ok((run.to_owned(), seal.to_owned()))
    })?;
    let [(run, seal)] = entries.as_slice() else {
        return Err("expected exactly one archived run".into());
    };
    let path = Path::new(run);
    let parts: Vec<_> = path.components().collect();
    if run != "."
        && !matches!(parts.as_slice(), [Component::Normal(runs), Component::Normal(id)]
        if *runs == std::ffi::OsStr::new("runs") && id.to_string_lossy().starts_with("run-"))
    {
        return Err("expected a relative archived run path".into());
    }
    replay(
        specs,
        &evidence.parent().unwrap_or(Path::new(".")).join(run),
        seal,
    )
}
