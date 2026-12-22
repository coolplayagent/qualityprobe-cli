//! Reconcile a build's independent behavior inventory with the current design.
//! These are reviewer judgments. They must never contribute assertion evidence.
use crate::domain::Specification;
use crate::infrastructure::{contents, literal_rows};
use crate::trace::Citations;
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

    let mut by_spec: HashMap<_, _> = specs.iter().map(|s| (s.id.as_str(), (s, false))).collect();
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
            behavior.disposition = match kind {
                "excluded" => Disposition::Excluded(target.into()),
                "aligned" | "conflict" | "pending" => {
                    let (spec, linked) = by_spec
                        .get_mut(target)
                        .ok_or_else(|| format!("unknown specification {target}"))?;
                    if spec.pending() != (kind == "pending") {
                        return Err(format!(
                            "{id}: disposition {kind} disagrees with specification {target}"
                        ));
                    }
                    *linked = true;
                    match kind {
                        "aligned" => Disposition::Aligned(spec),
                        "conflict" => Disposition::Conflict(spec),
                        _ => Disposition::Pending(spec),
                    }
                }
                _ => return Err(format!("{id}: unknown disposition {kind:?}")),
            };
            Ok(())
        },
    )?;
    let missing = specs
        .iter()
        .filter(|s| !s.pending() && !by_spec[s.id.as_str()].1)
        .collect();
    Ok(Review { behaviors, missing })
}
