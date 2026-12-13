//! Compare acceptance baselines using their declared specification identities.
use crate::domain::Specification;
use crate::infrastructure::{contents, rows};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub struct Change<'a> {
    pub kind: &'static str,
    pub before: Option<&'a Specification>,
    pub after: Option<&'a Specification>,
}

impl Change<'_> {
    pub fn id(&self) -> &str {
        &self
            .after
            .or(self.before)
            .expect("change has a specification")
            .id
    }

    pub fn needs_decision(&self) -> bool {
        self.before.is_some_and(|s| !s.pending())
            && matches!(self.kind, "REMOVED" | "TO_PENDING" | "EXPECTATION_CHANGED")
    }
}

pub fn compare<'a>(before: &'a [Specification], after: &'a [Specification]) -> Vec<Change<'a>> {
    if before == after {
        return Vec::new();
    }
    let old_ids: BTreeSet<_> = before.iter().map(|s| s.id.as_str()).collect();
    let mut remaining: BTreeMap<_, _> = after.iter().map(|s| (s.id.as_str(), s)).collect();
    let mut changes = Vec::new();
    for old in before {
        // Exact identities take precedence when a project declares both X and X-Q.
        let current = remaining.remove(old.id.as_str()).or_else(|| {
            let peer = match old.id.strip_suffix("-Q") {
                Some(base) if base.ends_with("-Q") => return None,
                Some(base) => base.to_owned(),
                None => format!("{}-Q", old.id),
            };
            if old_ids.contains(peer.as_str()) {
                None
            } else {
                remaining.remove(peer.as_str())
            }
        });
        let kind = match current {
            None => "REMOVED",
            Some(new) if !old.pending() && new.pending() => "TO_PENDING",
            Some(new) if old.pending() && !new.pending() => "CONFIRMED",
            Some(new) if old.expectation != new.expectation => "EXPECTATION_CHANGED",
            Some(new) if old.id != new.id => "ID_CHANGED",
            _ => continue,
        };
        changes.push(Change {
            kind,
            before: Some(old),
            after: current,
        });
    }
    changes.extend(remaining.into_values().map(|new| Change {
        kind: "ADDED",
        before: None,
        after: Some(new),
    }));
    changes
}

pub fn decisions(path: &Path) -> Result<BTreeMap<String, String>, String> {
    let mut result = BTreeMap::new();
    for (id, reference) in rows(
        path,
        &contents(path)?,
        Some("spec_id\tdecision_ref"),
        |[id, reference]| Ok((id.to_owned(), reference.to_owned())),
    )? {
        if result.insert(id.clone(), reference).is_some() {
            return Err(format!("{}: duplicate decision for {id}", path.display()));
        }
    }
    Ok(result)
}
