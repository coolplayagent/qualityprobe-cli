//! Publish a run only after its archived inputs reproduce the live verdict.
use crate::domain::plan::{CasePlan, Reconciliation};
use crate::domain::{Assessment, Binding, Entry, Report, Specification};
use crate::infrastructure::archive::{self, Sources};
use crate::infrastructure::{design, digest, junit, plan, pytest, snapshot_rows};
use std::fs;
use std::path::{Path, PathBuf};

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
    let run = dir
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("invalid generated run name")?;
    let revision = revision.unwrap_or(run);
    let inputs = RunInputs {
        artifacts,
        tests,
        native,
        revision,
        binding,
        target: None,
        recheck: None,
        case_plan,
    };
    let (report, seal) = capture(specs, dir, &inputs)?;
    let relative = format!("runs/{run}");
    // Keep the complete batch before publishing a pointer that concurrent readers can see.
    let _archived = temp.keep();
    archive::write_index(artifacts, &relative, &seal)?;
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
    pub recheck: Option<&'a Entry>,
    pub case_plan: Option<&'a Path>,
}

pub fn validate_revision(revision: &str) -> Result<(), String> {
    if revision.trim() != revision || revision.is_empty() || revision.chars().any(char::is_control)
    {
        return Err("expected a nonempty one-line revision".into());
    }
    Ok(())
}

pub(crate) fn capture(
    specs: Vec<Specification>,
    dir: &Path,
    inputs: &RunInputs<'_>,
) -> Result<(Report, String), String> {
    let revision = inputs.revision;
    validate_revision(revision)?;
    let mut sources = Sources::new(dir);
    sources.write("binding.txt", inputs.binding.name().as_bytes())?;
    sources.write("revision.txt", revision.as_bytes())?;
    sources.write("specs.tsv", design::export(&specs)?.as_bytes())?;
    if let Some(path) = inputs.case_plan {
        let plan = plan::canonical(path, &specs)?;
        sources.write(plan::FILE, plan.as_bytes())?;
    }
    for (i, path) in inputs.native.iter().enumerate() {
        let xml = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        sources.write(&format!("native-{i}.xml"), &xml)?;
    }
    if let Some(path) = inputs.tests {
        if inputs.target.is_some() {
            let frozen = fs::read(path).map_err(|e| e.to_string())?;
            sources.write("witness-test.py", &frozen)?;
        }
        pytest::run(
            path,
            dir,
            inputs.artifacts,
            revision,
            inputs.target,
            inputs.recheck,
        )?;
        sources.include("pytest.xml")?;
        sources.include("pytest.log")?;
    }
    let seal = sources.seal()?;
    let archive = replay(Some(specs), dir, &seal, None)?;
    archive::write_index(dir, ".", &seal)?;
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
        design::check_rows(current, archived)
    }
}

pub fn plan_checksum(path: &Path, specs: &[Specification]) -> Result<String, String> {
    Ok(digest(plan::canonical(path, specs)?.as_bytes()))
}

fn load_snapshot(
    sources: &mut Sources<'_>,
    dir: &Path,
    expected: Option<Vec<Specification>>,
) -> Result<Vec<Specification>, String> {
    let snapshot = sources
        .take_text("specs.tsv")?
        .ok_or("missing archived specifications")?;
    match expected {
        Some(specs) if snapshot == design::export(&specs)? => Ok(specs),
        Some(_) => Err("archived specifications differ from the current design baseline".into()),
        None => snapshot_rows(&dir.join("specs.tsv"), &snapshot),
    }
}

fn replay(
    expected: Option<Vec<Specification>>,
    dir: &Path,
    seal: &str,
    export: Option<&mut CasePlan>,
) -> Result<ArchivedRun, String> {
    let mut sources = Sources::open(dir, seal)?;
    let specs = load_snapshot(&mut sources, dir, expected)?;
    let revision = sources
        .take_text("revision.txt")?
        .ok_or("missing run revision")?;
    let recorded_binding = sources
        .take_text("binding.txt")?
        .as_deref()
        .map(Binding::parse)
        .transpose()?;
    // Archives from before binding modes allowed shared results and printed no binding line.
    let binding = recorded_binding.unwrap_or(Binding::Shared);
    let plan_checksum = sources.checksum(plan::FILE).map(str::to_owned);
    let plan = sources
        .take_text(plan::FILE)?
        .map(|text| plan::parse(&dir.join(plan::FILE), &text, &specs))
        .transpose()?;
    let mut cases = Reconciliation::new(plan, export);
    let mut assessment = Assessment::new(specs)?;
    sources.read_reports(|name, xml| {
        junit::import(xml, &revision, name, binding, &mut cases, &mut assessment)
    })?;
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
        plan_checksum,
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
    plan::export(&plan)
}

fn read_archive(
    specs: Option<Vec<Specification>>,
    evidence: &Path,
    export: Option<&mut CasePlan>,
) -> Result<ArchivedRun, String> {
    let (directory, seal) = archive::read_index(evidence)?;
    replay(specs, &directory, &seal, export)
}
