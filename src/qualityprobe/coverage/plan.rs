//! Required bindings use raw testcase identities, never the rendered report labels.
use crate::domain::{Report, Specification};
use crate::infrastructure::contents;
use std::collections::{BTreeSet, HashSet};
use std::path::Path;

const HEADER: &str = "spec_id\trunner\tclassname\tname";
pub(crate) const FILE: &str = "case-plan.tsv";

#[derive(Default)]
pub struct CasePlan {
    // A canonical TSV row is a lossless key. The parser and JUnit importer both
    // reject control characters, including tabs, in every component.
    rows: BTreeSet<String>,
}

impl CasePlan {
    pub fn read(path: &Path, specs: &[Specification]) -> Result<Self, String> {
        Self::parse(path, &contents(path)?, specs)
    }

    pub(crate) fn parse(path: &Path, text: &str, specs: &[Specification]) -> Result<Self, String> {
        let confirmed: HashSet<_> = specs
            .iter()
            .filter(|s| !s.pending())
            .map(|s| s.id.as_str())
            .collect();
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return Err(format!(
                "{}: expected TSV header {HEADER:?}",
                path.display()
            ));
        }
        let mut rows = BTreeSet::new();
        for (index, line) in lines.enumerate() {
            let invalid =
                |reason: &str| format!("{}:{}: {reason}: {line:?}", path.display(), index + 2);
            let mut fields = line.split('\t');
            let [Some(id), Some(runner), Some(class), Some(name), None] =
                std::array::from_fn(|_| fields.next())
            else {
                return Err(invalid("expected four case plan fields"));
            };
            if !confirmed.contains(id) {
                return Err(invalid("unknown or pending specification"));
            }
            if !matches!(runner, "junit" | "pytest") || (runner == "pytest" && !class.is_empty()) {
                return Err(invalid("expected junit or pytest with an empty classname"));
            }
            if name.trim().is_empty() || name.chars().chain(class.chars()).any(char::is_control) {
                return Err(invalid("invalid case name or classname"));
            }
            if !rows.insert(line.to_owned()) {
                return Err(invalid("duplicate required binding"));
            }
        }
        if rows.is_empty() {
            return Err(format!("{}: empty case plan", path.display()));
        }
        Ok(Self { rows })
    }

    pub fn export(&self) -> Result<String, String> {
        if self.rows.is_empty() {
            return Err("no bound testcases in this archive".into());
        }
        let mut tsv = format!("{HEADER}\n");
        for row in &self.rows {
            tsv.push_str(row);
            tsv.push('\n');
        }
        Ok(tsv)
    }
}

/// Track only outstanding requirements. The export command also collects observed
/// bindings, including skips and errors. Ordinary runs build no additional index.
pub(crate) struct Reconciliation<'a> {
    missing: CasePlan,
    required: usize,
    export: Option<&'a mut CasePlan>,
    key: String,
}

impl<'a> Reconciliation<'a> {
    pub fn new(plan: Option<CasePlan>, export: Option<&'a mut CasePlan>) -> Self {
        let missing = plan.unwrap_or_default();
        Self {
            required: missing.rows.len(),
            missing,
            export,
            key: String::new(),
        }
    }

    pub fn observe(&mut self, id: &str, runner: &str, class: &str, name: &str) {
        if self.missing.rows.is_empty() && self.export.is_none() {
            return;
        }
        self.key.clear();
        for field in [id, runner, class] {
            self.key.push_str(field);
            self.key.push('\t');
        }
        self.key.push_str(name);
        self.missing.rows.remove(&self.key);
        if let Some(plan) = &mut self.export {
            plan.rows.insert(self.key.clone());
        }
    }

    pub fn finish(mut self, report: &mut Report) {
        if self.required == 0 {
            return;
        }
        report.required_bindings = Some((self.required - self.missing.rows.len(), self.required));
        if !self.missing.rows.is_empty() {
            let mut by_id: std::collections::HashMap<_, _> = report
                .entries
                .iter_mut()
                .map(|e| (e.spec.id.as_str(), &mut e.absent))
                .collect();
            for row in &self.missing.rows {
                let (id, identity) = row.split_once('\t').expect("validated case plan");
                by_id
                    .get_mut(id)
                    .expect("validated specification")
                    .push(identity.to_owned());
            }
        }
        if let Some(plan) = self.export {
            // A fresh export from a partial run must never drop an earlier obligation.
            plan.rows.append(&mut self.missing.rows);
        }
    }
}
