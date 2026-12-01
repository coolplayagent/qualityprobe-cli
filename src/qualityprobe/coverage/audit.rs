//! Record one test run and review its evidence against the approved plan.
use crate::application::assess_bindings;
use crate::design;
use crate::domain::{Outcome, Report, Specification};
use crate::infrastructure::{bazel, contents, rows, write_atomic, PLAN_HEADER};
use crate::plan::{Binding, Method, TestCase};
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

pub const EVIDENCE_HEADER: &str =
    "spec_id\tsource_doc\tsection\tmodule\tdescription\tmethod\ttarget\tassertion\tresult\tlog";

fn write(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

pub enum Destination<'a> {
    NewRun(&'a Path),
    Project(&'a Path),
}

struct Recording {
    dir: PathBuf,
    project_index: Option<PathBuf>,
    log_prefix: String,
    rows: Vec<(String, String)>,
}

impl Recording {
    fn new(destination: Destination<'_>, bindings: &[Binding]) -> Result<Self, String> {
        let (dir, project_index, log_prefix) = match destination {
            Destination::NewRun(path) => {
                fs::create_dir(path).map_err(|e| {
                    format!("could not create new run directory {}: {e}", path.display())
                })?;
                (path.to_owned(), None, String::new())
            }
            Destination::Project(path) => {
                let runs = path.join("runs");
                fs::create_dir_all(&runs).map_err(|e| format!("{}: {e}", runs.display()))?;
                let dir = tempfile::Builder::new()
                    .prefix("run-")
                    .tempdir_in(&runs)
                    .map_err(|e| format!("{}: {e}", runs.display()))?
                    .keep();
                let name = dir
                    .file_name()
                    .and_then(|n| n.to_str())
                    .ok_or("invalid run directory name")?;
                let prefix = format!("runs/{name}/");
                (dir, Some(path.join("evidence.tsv")), prefix)
            }
        };
        fs::create_dir(dir.join("logs")).map_err(|e| e.to_string())?;
        let mut plan = format!("{PLAN_HEADER}\n");
        for b in bindings {
            plan.push_str(
                &[&b.spec_id, b.method.name(), b.case.target(), b.case.name()].join("\t"),
            );
            plan.push('\n');
        }
        write(&dir.join("plan.tsv"), &plan)?;
        Ok(Self {
            dir,
            project_index,
            log_prefix,
            rows: Vec::new(),
        })
    }

    fn append(
        &mut self,
        spec: &Specification,
        binding: &Binding,
        outcome: Outcome,
        log: &str,
    ) -> Result<(), String> {
        let mut row = design::fields(spec)?.to_vec();
        row.extend([
            binding.method.name(),
            binding.case.target(),
            binding.case.name(),
            outcome.name(),
        ]);
        self.rows.push((row.join("\t"), log.to_owned()));
        Ok(())
    }

    fn render(&self, prefix: &str) -> String {
        let mut tsv = format!("{EVIDENCE_HEADER}\n");
        for (fields, log) in &self.rows {
            tsv.push_str(fields);
            tsv.push('\t');
            tsv.push_str(prefix);
            tsv.push_str(log);
            tsv.push('\n');
        }
        tsv
    }

    fn finish(self) -> Result<(), String> {
        write_atomic(&self.dir.join("evidence.tsv"), &self.render(""))?;
        if let Some(index) = &self.project_index {
            write_atomic(index, &self.render(&self.log_prefix))?;
        }
        Ok(())
    }
}

pub fn verify(
    specs: Vec<Specification>,
    bindings: Vec<Binding>,
    destination: Option<Destination<'_>>,
    mut run: impl FnMut(&TestCase) -> Result<bazel::Execution, String>,
) -> Result<Report, String> {
    if destination.is_some() && specs.iter().any(|s| s.source.is_none()) {
        return Err("recording an auditable run requires source-bound specifications".into());
    }
    let mut recording = destination
        .map(|p| Recording::new(p, &bindings))
        .transpose()?;
    let mut results = HashMap::<TestCase, (Outcome, Option<String>)>::new();
    let report = assess_bindings(specs, bindings, |spec, binding| {
        let number = results.len() + 1;
        let (outcome, path) = match results.entry(binding.case.clone()) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => {
                let result = run(&binding.case)?;
                let path = if let Some(r) = &recording {
                    let name = format!("logs/{number:04}.log");
                    write(&r.dir.join(&name), &result.log)?;
                    Some(name)
                } else {
                    None
                };
                e.insert((result.outcome, path))
            }
        };
        if let (Some(r), Some(log)) = (&mut recording, path.as_deref()) {
            r.append(spec, binding, *outcome, log)?;
            return Ok((*outcome, Some(format!("{}{log}", r.log_prefix))));
        }
        Ok((*outcome, path.clone()))
    })?;
    if let Some(r) = recording {
        r.finish()?;
    }
    Ok(report)
}

pub fn review(
    specs: Vec<Specification>,
    bindings: Vec<Binding>,
    path: &Path,
) -> Result<Report, String> {
    let base = path.parent().unwrap_or(Path::new("."));
    let by_id: HashMap<_, _> = specs.iter().map(|s| (s.id.as_str(), s)).collect();
    let evidence = rows(
        path,
        &contents(path)?,
        Some(EVIDENCE_HEADER),
        |[id, doc, section, module, description, method, target, assertion, result, log]| {
            let spec = by_id
                .get(id)
                .ok_or_else(|| format!("evidence references unknown specification '{id}'"))?;
            if design::fields(spec)? != [id, doc, section, module, description] {
                return Err(format!("{id}: evidence metadata differs from the design"));
            }
            let binding = Binding {
                spec_id: id.into(),
                method: Method::parse(method)?,
                case: TestCase::new(target, assertion)?,
            };
            if !Path::new(log)
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
            {
                return Err(format!("expected a relative run log path, got '{log}'"));
            }
            let observed = bazel::replay(&binding.case, &contents(&base.join(log))?)
                .map_err(|e| format!("{log}: {e}"))?;
            if observed.name() != result {
                return Err(format!(
                    "{id}: declared {result}, log shows {}",
                    observed.name()
                ));
            }
            Ok((binding, (observed, log.to_owned())))
        },
    )?;
    let mut records = HashMap::new();
    for (binding, record) in evidence {
        if let Some(previous) = records.insert(binding, record.clone()) {
            if previous != record {
                return Err("conflicting evidence for one planned binding".into());
            }
        }
    }
    let report = assess_bindings(specs, bindings, |_, b| {
        Ok(records
            .remove(b)
            .map(|(result, log)| (result, Some(log)))
            .unwrap_or((Outcome::Unrecorded, None)))
    })?;
    if let Some(extra) = records.keys().next() {
        return Err(format!(
            "{}: unplanned evidence for {} {}",
            extra.spec_id,
            extra.case.target(),
            extra.case.name()
        ));
    }
    Ok(report)
}
