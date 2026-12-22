//! Match required bindings by raw identity, independently of outcomes or display labels.
use super::Report;
use std::collections::{BTreeSet, HashMap};

#[derive(Default)]
pub(crate) struct CasePlan {
    rows: BTreeSet<String>,
}

// The input adapters reject tabs in all four fields. Reuse one buffer when
// matching observations, including different cases with the same display label.
fn encode(key: &mut String, id: &str, runner: &str, class: &str, name: &str) {
    key.clear();
    for field in [id, runner, class] {
        key.push_str(field);
        key.push('\t');
    }
    key.push_str(name);
}

impl CasePlan {
    pub(crate) fn require(
        &mut self,
        id: &str,
        runner: &str,
        class: &str,
        name: &str,
    ) -> Result<(), &'static str> {
        if !matches!(runner, "junit" | "pytest") || (runner == "pytest" && !class.is_empty()) {
            return Err("expected junit or pytest with an empty classname");
        }
        if name.trim().is_empty() || name.chars().chain(class.chars()).any(char::is_control) {
            return Err("invalid case name or classname");
        }
        let mut key = String::with_capacity(id.len() + runner.len() + class.len() + name.len() + 3);
        encode(&mut key, id, runner, class, name);
        if !self.rows.insert(key) {
            return Err("duplicate required binding");
        }
        Ok(())
    }

    pub(crate) fn bindings(&self) -> &BTreeSet<String> {
        &self.rows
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
        encode(&mut self.key, id, runner, class, name);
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
            let mut by_id: HashMap<_, _> = report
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
