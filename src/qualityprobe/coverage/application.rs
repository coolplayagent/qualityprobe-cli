//! Reconcile evidence incrementally so large archives do not need a second copy of every result.
use crate::domain::{Entry, Evidence, Outcome, Report, Specification};
use std::collections::HashMap;

pub(crate) struct Assessment {
    entries: Vec<Entry>,
    positions: HashMap<String, usize>,
}

impl Assessment {
    pub(crate) fn new(specs: Vec<Specification>) -> Result<Self, String> {
        if specs.is_empty() {
            return Err("at least one specification is required".into());
        }
        let mut entries = Vec::with_capacity(specs.len());
        let mut positions = HashMap::with_capacity(specs.len());
        for spec in specs {
            if positions.insert(spec.id.clone(), entries.len()).is_some() {
                return Err(format!("duplicate specification ID '{}'", spec.id));
            }
            entries.push(Entry {
                spec,
                assertions: Vec::new(),
                absent: Vec::new(),
            });
        }
        Ok(Self { entries, positions })
    }

    pub(crate) fn record(
        &mut self,
        id: &str,
        assertion: String,
        outcome: Outcome,
    ) -> Result<(), String> {
        let position = self
            .positions
            .get(id)
            .ok_or_else(|| format!("evidence references unknown specification '{id}'"))?;
        self.entries[*position]
            .assertions
            .push((assertion, outcome));
        Ok(())
    }

    pub(crate) fn finish(mut self) -> Report {
        // Most specifications have only a few checks. Pay the sorting cost
        // once, preserving distinct outcomes even for a repeated case name.
        for entry in &mut self.entries {
            entry.assertions.sort_unstable();
            entry.assertions.dedup();
        }
        Report {
            entries: self.entries,
            binding: None,
            required_bindings: None,
        }
    }
}

pub fn assess(specs: Vec<Specification>, evidence: Vec<Evidence>) -> Result<Report, String> {
    let mut assessment = Assessment::new(specs)?;
    for record in evidence {
        assessment.record(&record.spec_id, record.assertion, record.outcome)?;
    }
    Ok(assessment.finish())
}
