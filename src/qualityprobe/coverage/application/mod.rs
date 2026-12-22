//! Coordinate acceptance, replay and review of a specification baseline.
pub mod audit;
pub mod challenge;
pub mod implementation;
pub mod inspection;
pub mod trace;

use crate::domain::{Assessment, Evidence, Report, Specification};
use std::collections::HashMap;

/// Assess unarchived, self-reported evidence from the legacy TSV interface.
pub fn assess(specs: Vec<Specification>, evidence: Vec<Evidence>) -> Result<Report, String> {
    let mut assessment = Assessment::new(specs)?;
    for record in evidence {
        assessment.record(&record.spec_id, record.assertion, record.outcome)?;
    }
    Ok(assessment.finish())
}

/// Track which design IDs a set of source citations or behavior mappings accounts for.
/// Several links may refer to one specification. Missing IDs retain their design order.
struct SpecLinks<'a> {
    specs: &'a [Specification],
    positions: HashMap<&'a str, usize>,
    linked: Vec<bool>,
}

impl<'a> SpecLinks<'a> {
    fn new(specs: &'a [Specification]) -> Self {
        let positions = specs
            .iter()
            .enumerate()
            .map(|(i, spec)| (spec.id.as_str(), i))
            .collect();
        Self {
            specs,
            positions,
            linked: vec![false; specs.len()],
        }
    }

    fn link(
        &mut self,
        id: &str,
        pending: bool,
        mismatch: impl FnOnce() -> String,
    ) -> Result<&'a Specification, String> {
        let &index = self
            .positions
            .get(id)
            .ok_or_else(|| format!("unknown specification {id}"))?;
        let spec = &self.specs[index];
        if spec.pending() != pending {
            return Err(mismatch());
        }
        self.linked[index] = true;
        Ok(spec)
    }

    fn missing(self) -> impl Iterator<Item = &'a Specification> {
        self.specs
            .iter()
            .zip(self.linked)
            .filter_map(|(spec, linked)| (!linked).then_some(spec))
    }
}
