use crate::domain::Outcome;
use crate::domain::{Entry, Evidence, Report, Specification};
use crate::plan::Binding;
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
    Ok(Report { entries })
}

/// Validate all IDs before executing any user test.
pub fn assess_bindings(
    specs: Vec<Specification>,
    bindings: Vec<Binding>,
    mut observe: impl FnMut(&Specification, &Binding) -> Result<(Outcome, Option<String>), String>,
) -> Result<Report, String> {
    let mut report = assess(specs, Vec::new())?;
    let positions: HashMap<_, _> = report
        .entries
        .iter()
        .enumerate()
        .map(|(i, e)| (e.spec.id.as_str(), i))
        .collect();
    let mut seen = std::collections::HashSet::new();
    let mut bound = Vec::new();
    for b in bindings {
        let i = positions
            .get(b.spec_id.as_str())
            .copied()
            .ok_or_else(|| format!("test plan references unknown specification '{}'", b.spec_id))?;
        if seen.insert(b.clone()) {
            bound.push((i, b));
        }
    }
    for (index, binding) in bound {
        let entry = &mut report.entries[index];
        let (outcome, log) = observe(&entry.spec, &binding)?;
        let mut label = format!(
            "{} {} {}",
            binding.method.name(),
            binding.case.target(),
            binding.case.name()
        );
        if let Some(log) = log {
            label.push_str(&format!(" [{log}]"));
        }
        entry.assertions.insert((label, outcome));
    }
    Ok(report)
}
