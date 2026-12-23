//! Collect assertions incrementally without retaining a second copy of each shard.
use super::{Entry, Outcome, Property, Report, Specification};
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
                properties: Vec::new(),
            });
        }
        Ok(Self { entries, positions })
    }

    fn entry(&mut self, id: &str) -> Result<&mut Entry, String> {
        let position = self
            .positions
            .get(id)
            .ok_or_else(|| format!("evidence references unknown specification '{id}'"))?;
        Ok(&mut self.entries[*position])
    }

    pub(crate) fn record(
        &mut self,
        id: &str,
        assertion: String,
        outcome: Outcome,
    ) -> Result<(), String> {
        self.entry(id)?.assertions.push((assertion, outcome));
        Ok(())
    }

    pub(crate) fn record_property(&mut self, id: &str, property: Property) -> Result<(), String> {
        self.entry(id)?.properties.push(property);
        Ok(())
    }

    pub(crate) fn finish(mut self) -> Report {
        // Most specifications have only a few checks. Pay the sorting cost
        // once, preserving distinct outcomes even for a repeated case name.
        for entry in &mut self.entries {
            entry.assertions.sort_unstable();
            entry.assertions.dedup();
            entry
                .properties
                .sort_unstable_by(|a, b| a.name.cmp(&b.name));
        }
        Report {
            entries: self.entries,
            binding: None,
            required_bindings: None,
        }
    }
}
