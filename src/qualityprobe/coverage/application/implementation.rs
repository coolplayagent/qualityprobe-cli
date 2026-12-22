//! Reconcile a build's independent behavior inventory with the current design.
//! These are reviewer judgments. They must never contribute assertion evidence.
use super::SpecLinks;
use crate::domain::Specification;
use crate::infrastructure::citations::Citations;
use crate::infrastructure::{contents, literal_rows};
use std::collections::HashMap;
use std::path::Path;

const INVENTORY: &str = "revision\tbehavior_id\tsource\tanchor\tquote\tobservation";
const MAPPING: &str = "revision\tbehavior_id\tdisposition\ttarget";

pub enum Disposition<'a> {
    Aligned(&'a Specification),
    Conflict(&'a Specification),
    Pending(&'a Specification),
    Excluded(String),
    Unmapped,
}

impl<'a> Disposition<'a> {
    fn resolve(
        id: &str,
        kind: &str,
        target: &str,
        links: &mut SpecLinks<'a>,
    ) -> Result<Self, String> {
        let mut spec = || {
            links.link(target, kind == "pending", || {
                format!("{id}: disposition {kind} disagrees with specification {target}")
            })
        };
        match kind {
            "aligned" => Ok(Self::Aligned(spec()?)),
            "conflict" => Ok(Self::Conflict(spec()?)),
            "pending" => Ok(Self::Pending(spec()?)),
            "excluded" => Ok(Self::Excluded(target.into())),
            _ => Err(format!("{id}: unknown disposition {kind:?}")),
        }
    }
}

pub struct Behavior<'a> {
    pub id: String,
    pub location: String,
    pub observation: String,
    pub disposition: Disposition<'a>,
}

pub struct Review<'a> {
    pub behaviors: Vec<Behavior<'a>>,
    pub missing: Vec<&'a Specification>,
}

impl Review<'_> {
    pub fn mapped_count(&self) -> usize {
        self.behaviors
            .iter()
            .filter(|b| !matches!(b.disposition, Disposition::Unmapped))
            .count()
    }

    pub fn complete(&self) -> bool {
        self.missing.is_empty()
            && self.behaviors.iter().all(|b| {
                matches!(
                    b.disposition,
                    Disposition::Aligned(_) | Disposition::Excluded(_)
                )
            })
    }
}

pub fn review<'a>(
    specs: &'a [Specification],
    revision: &str,
    root: &Path,
    inventory: &Path,
    mapping: &Path,
) -> Result<Review<'a>, String> {
    let check_revision = |build: &str| {
        if build != revision {
            return Err(format!("expected revision {revision:?}, got {build:?}"));
        }
        Ok(())
    };
    let text = contents(inventory)?;
    let mut citations = Citations::default();
    let mut positions = HashMap::new();
    let mut behaviors = literal_rows(
        inventory,
        &text,
        Some(INVENTORY),
        |line, [build, id, source, anchor, quote, observation]| {
            check_revision(build)?;
            if positions.insert(id, positions.len()).is_some() {
                return Err(format!("duplicate behavior {id}"));
            }
            citations.add(line, source, anchor, quote)?;
            Ok(Behavior {
                id: id.into(),
                location: format!("{source}:{anchor}"),
                observation: observation.into(),
                disposition: Disposition::Unmapped,
            })
        },
    )?;
    // Check every observation, including excluded and still-unmapped ones.
    citations.validate(root, inventory, false)?;

    let mut links = SpecLinks::new(specs);
    literal_rows(
        mapping,
        &contents(mapping)?,
        Some(MAPPING),
        |_, [build, id, kind, target]| {
            check_revision(build)?;
            let index = positions
                .get(id)
                .ok_or_else(|| format!("unknown behavior {id}"))?;
            let behavior = &mut behaviors[*index];
            if !matches!(behavior.disposition, Disposition::Unmapped) {
                return Err(format!("duplicate mapping for behavior {id}"));
            }
            behavior.disposition = Disposition::resolve(id, kind, target, &mut links)?;
            Ok(())
        },
    )?;
    let missing = links.missing().filter(|spec| !spec.pending()).collect();
    Ok(Review { behaviors, missing })
}
