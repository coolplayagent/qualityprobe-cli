use crate::domain::Outcome;
use crate::domain::{Entry, Evidence, Report, Specification};
use crate::plan::{Binding, TestCase};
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

/// Verify the full binding list before launching the first test.
pub fn verify(
    specs: Vec<Specification>,
    bindings: Vec<Binding>,
    mut run: impl FnMut(&TestCase) -> Result<Outcome, String>,
) -> Result<Report, String> {
    let mut report = assess(specs, Vec::new())?;
    let positions: HashMap<_, _> = report
        .entries
        .iter()
        .enumerate()
        .map(|(index, entry)| (entry.spec.id.as_str(), index))
        .collect();
    let bound: Vec<_> = bindings
        .into_iter()
        .map(|binding| {
            let index = positions
                .get(binding.spec_id.as_str())
                .copied()
                .ok_or_else(|| {
                    format!(
                        "test plan references unknown specification '{}'",
                        binding.spec_id
                    )
                })?;
            Ok((index, binding))
        })
        .collect::<Result<_, String>>()?;

    let mut results = HashMap::new();
    for (index, binding) in bound {
        let assertion = format!(
            "{} {} {}",
            binding.method.name(),
            binding.case.target(),
            binding.case.name()
        );
        let outcome = match results.entry(binding.case) {
            std::collections::hash_map::Entry::Occupied(entry) => *entry.get(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                let outcome = run(entry.key())?;
                *entry.insert(outcome)
            }
        };
        report.entries[index]
            .assertions
            .insert((assertion, outcome));
    }
    Ok(report)
}
