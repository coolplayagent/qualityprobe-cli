use crate::domain::{Entry, Evidence, Report, Specification};
use std::collections::{BTreeSet, HashMap};

pub fn assess(specs: Vec<Specification>, evidence: Vec<Evidence>) -> Result<Report, String> {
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
            assertions: BTreeSet::new(),
        });
    }

    for record in evidence {
        let position = positions.get(&record.spec_id).ok_or_else(|| {
            format!(
                "evidence references unknown specification '{}'",
                record.spec_id
            )
        })?;
        entries[*position]
            .assertions
            .insert((record.assertion, record.outcome));
    }
    Ok(Report {
        entries,
        binding: None,
    })
}
