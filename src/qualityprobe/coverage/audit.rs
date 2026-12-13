//! Publish a run only after its archived inputs reproduce the live verdict.
use crate::application::Assessment;
use crate::design;
use crate::domain::{Binding, Report, Specification};
use crate::infrastructure::{contents, digest, file_digest, rows, write_atomic};
use crate::junit;
use crate::plan::{self, CasePlan, Reconciliation};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

const INDEX: &str = "run\tsources_sha256";
const SOURCES: &str = "file\tsha256";
const PYTEST: &str = include_str!("pytest_runner.py");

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

pub struct PublishedRun {
    pub report: Report,
    /// Relative to the artifact directory, independent of the mutable latest index.
    pub evidence: String,
}

pub fn verify(
    artifacts: &Path,
    specs: Vec<Specification>,
    tests: Option<&Path>,
    native: &[PathBuf],
    revision: Option<&str>,
    binding: Binding,
    case_plan: Option<&Path>,
) -> Result<PublishedRun, String> {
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
        case_plan,
    };
    let (report, seal) = capture(specs, dir, &inputs)?;
    let relative = format!("runs/{run}");
    let index = format!("{INDEX}\n{relative}\t{seal}\n");
    let _archived = temp.keep();
    write_atomic(&artifacts.join("evidence.tsv"), &index)?;
    Ok(PublishedRun {
        report,
        evidence: format!("{relative}/evidence.tsv"),
    })
}

pub(crate) struct RunInputs<'a> {
    pub artifacts: &'a Path,
    pub tests: Option<&'a Path>,
    pub native: &'a [PathBuf],
    pub revision: &'a str,
    pub binding: Binding,
    pub target: Option<&'a Path>,
    pub case_plan: Option<&'a Path>,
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
    if let Some(path) = inputs.case_plan {
        let plan = CasePlan::read(path, &specs)?.export()?;
        record(dir, plan::FILE, plan.as_bytes(), &mut files)?;
    }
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
            files.insert(name.into(), file_digest(&dir.join(name))?);
        }
    }
    let mut sources = format!("{SOURCES}\n");
    for (name, checksum) in files {
        sources.push_str(&format!("{name}\t{checksum}\n"));
    }
    write_atomic(&dir.join("sources.tsv"), &sources)?;
    let seal = digest(sources.as_bytes());
    let archive = replay(Some(specs), dir, &seal, None)?;
    write_atomic(&dir.join("evidence.tsv"), &format!("{INDEX}\n.\t{seal}\n"))?;
    Ok((archive.report, seal))
}

pub struct ArchivedRun {
    pub directory: PathBuf,
    pub revision: String,
    pub report: Report,
    pub plan_checksum: Option<String>,
}

impl ArchivedRun {
    /// A sealed batch and a supplied design may use different row orders.
    pub fn check_design(&self, current: &[Specification]) -> Result<(), String> {
        let archived = self.report.entries.iter().map(|entry| &entry.spec);
        if current.iter().eq(archived.clone()) {
            return Ok(());
        }
        design::check(current, &archived.cloned().collect::<Vec<_>>())
    }
}

pub fn plan_checksum(path: &Path, specs: &[Specification]) -> Result<String, String> {
    Ok(digest(CasePlan::read(path, specs)?.export()?.as_bytes()))
}

fn checked_text(dir: &Path, name: &str, expected: &str) -> Result<String, String> {
    let bytes = fs::read(dir.join(name)).map_err(|e| format!("{name}: {e}"))?;
    if digest(&bytes) != expected {
        return Err(format!("{name}: run source checksum mismatch"));
    }
    String::from_utf8(bytes).map_err(|e| format!("{name}: {e}"))
}

fn replay(
    expected: Option<Vec<Specification>>,
    dir: &Path,
    seal: &str,
    export: Option<&mut CasePlan>,
) -> Result<ArchivedRun, String> {
    let path = dir.join("sources.tsv");
    let sources = contents(&path)?;
    if digest(sources.as_bytes()) != seal {
        return Err("run source inventory checksum mismatch".into());
    }
    let mut files = BTreeMap::new();
    for (name, hash) in rows(&path, &sources, Some(SOURCES), |[name, hash]| {
        Ok((name, hash))
    })? {
        if !matches!(Path::new(name).components().next(), Some(Component::Normal(part)) if part == name)
        {
            return Err("invalid run source path".into());
        }
        if files.insert(name, hash).is_some() {
            return Err("duplicate run source".into());
        }
    }
    let snapshot = checked_text(
        dir,
        "specs.tsv",
        files
            .remove("specs.tsv")
            .ok_or("missing archived specifications")?,
    )?;
    let specs = match expected {
        Some(specs) if snapshot == design::export(&specs)? => specs,
        Some(_) => {
            return Err("archived specifications differ from the current design baseline".into())
        }
        None => rows(
            &dir.join("specs.tsv"),
            &snapshot,
            Some(design::SPEC_HEADER),
            |f| Ok(design::from_fields(f)),
        )?,
    };
    drop(snapshot);
    let revision = checked_text(
        dir,
        "revision.txt",
        files.remove("revision.txt").ok_or("missing run revision")?,
    )?;
    let recorded_binding = files
        .remove("binding.txt")
        .map(|hash| Binding::parse(&checked_text(dir, "binding.txt", hash)?))
        .transpose()?;
    let binding = recorded_binding.unwrap_or(Binding::Shared);
    let plan_checksum = files.remove(plan::FILE);
    let plan = plan_checksum
        .map(|hash| {
            let text = checked_text(dir, plan::FILE, hash)?;
            CasePlan::parse(&dir.join(plan::FILE), &text, &specs)
        })
        .transpose()?;
    let mut cases = Reconciliation::new(plan, export);
    if files.contains_key("pytest.log") != files.contains_key("pytest.xml") {
        return Err("incomplete pytest evidence".into());
    }
    if files.contains_key("witness-test.py") && !files.contains_key("pytest.xml") {
        return Err("missing execution evidence for archived witness test".into());
    }
    // Hash logs and witnesses without retaining them. Parse each XML from the
    // very bytes that were checked, then release it before reading the next shard.
    let mut assessment = Assessment::new(specs)?;
    for (name, hash) in files {
        if matches!(name, "pytest.log" | "witness-test.py") {
            if file_digest(&dir.join(name))? != hash {
                return Err(format!("{name}: run source checksum mismatch"));
            }
            continue;
        }
        if name != "pytest.xml" && !(name.starts_with("native-") && name.ends_with(".xml")) {
            return Err(format!("unexpected run source {name}"));
        }
        let xml = checked_text(dir, name, hash)?;
        junit::import(&xml, &revision, name, binding, &mut cases, &mut assessment)
            .map_err(|e| format!("{name}: {e}"))?;
    }
    let mut report = assessment.finish();
    report.binding = recorded_binding;
    cases.finish(&mut report);
    if let Some(entry) = report
        .entries
        .iter()
        .find(|e| e.pending() && !e.assertions.is_empty())
    {
        return Err(format!("evidence bound to pending spec {}", entry.spec.id));
    }
    Ok(ArchivedRun {
        directory: dir.to_owned(),
        revision,
        report,
        plan_checksum: plan_checksum.map(str::to_owned),
    })
}

pub fn review(specs: Vec<Specification>, evidence: &Path) -> Result<Report, String> {
    Ok(review_archive(Some(specs), evidence)?.report)
}

pub fn review_archive(
    specs: Option<Vec<Specification>>,
    evidence: &Path,
) -> Result<ArchivedRun, String> {
    read_archive(specs, evidence, None)
}

pub fn export_cases(evidence: &Path) -> Result<String, String> {
    let mut plan = CasePlan::default();
    read_archive(None, evidence, Some(&mut plan))?;
    plan.export()
}

fn read_archive(
    specs: Option<Vec<Specification>>,
    evidence: &Path,
    export: Option<&mut CasePlan>,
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
    let root = evidence
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let directory = if run == "." {
        root.to_owned()
    } else {
        root.join(path)
    };
    replay(specs, &directory, seal, export)
}
