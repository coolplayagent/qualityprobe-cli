//! Check whether the archive belongs to the requested build before disclosing its counts.
use super::audit;
use super::implementation::Review;
pub use crate::domain::changes::{compare, Change};
use crate::domain::{Report, Specification};
use crate::infrastructure::{contents, rows};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const NEEDS_REVIEW: &str = "NEEDS_REVIEW";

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

pub struct Target<'a> {
    pub revision: &'a str,
    pub evidence: &'a Path,
    pub case_plan: Option<&'a Path>,
    pub decisions: Option<&'a Path>,
    pub require_decisions: bool,
}

pub enum Mismatch {
    Revision,
    Baseline(String),
    CasePlan {
        expected: String,
        archived: Option<String>,
    },
}

pub struct CheckedArchive {
    pub directory: PathBuf,
    pub revision: String,
    /// A stale archive can explain every mismatch, but cannot supply the target's report.
    pub report: Result<Report, Vec<Mismatch>>,
}

pub struct Inspection<'a> {
    pub previous_count: usize,
    pub confirmed_count: usize,
    pub changes: Vec<Change<'a>>,
    pub required_references: Option<(usize, usize)>,
    pub implementation: Option<Review<'a>>,
    pub archive: Option<CheckedArchive>,
    references: BTreeMap<String, String>,
}

impl Target<'_> {
    pub fn inspect<'a>(
        &self,
        previous: &'a [Specification],
        current: &'a [Specification],
        implementation: Option<Review<'a>>,
    ) -> Result<Inspection<'a>, String> {
        let plan = self
            .case_plan
            .map(|path| audit::plan_checksum(path, current))
            .transpose()?;
        let mut references = self
            .decisions
            .map(decisions)
            .transpose()?
            .unwrap_or_default();
        references.retain(|_, reference| reference != NEEDS_REVIEW);
        let archive = self.check_archive(current, plan)?;

        let changes = compare(previous, current);
        let required_references = self.require_decisions.then(|| {
            let mut provided = 0;
            let mut required = 0;
            for change in changes.iter().filter(|change| change.needs_decision()) {
                required += 1;
                provided += usize::from(references.contains_key(change.id()));
            }
            (provided, required)
        });
        let confirmed = |specs: &[Specification]| specs.iter().filter(|s| !s.pending()).count();
        Ok(Inspection {
            previous_count: confirmed(previous),
            confirmed_count: confirmed(current),
            changes,
            references,
            required_references,
            implementation,
            archive,
        })
    }

    fn check_archive(
        &self,
        current: &[Specification],
        plan: Option<String>,
    ) -> Result<Option<CheckedArchive>, String> {
        if !self.evidence.try_exists().map_err(|e| e.to_string())? {
            return Ok(None);
        }
        let archive = audit::review_archive(None, self.evidence)
            .map_err(|e| format!("{}: {e}", self.evidence.display()))?;
        let mut issues = Vec::new();
        if archive.revision != self.revision {
            issues.push(Mismatch::Revision);
        }
        if let Err(reason) = archive.check_design(current) {
            issues.push(Mismatch::Baseline(reason));
        }
        if let Some(expected) = plan {
            if Some(&expected) != archive.plan_checksum.as_ref() {
                issues.push(Mismatch::CasePlan {
                    expected,
                    archived: archive.plan_checksum,
                });
            }
        }
        let report = if issues.is_empty() {
            Ok(archive.report)
        } else {
            Err(issues)
        };
        Ok(Some(CheckedArchive {
            directory: archive.directory,
            revision: archive.revision,
            report,
        }))
    }
}

impl Inspection<'_> {
    pub fn decision_for(&self, change: &Change<'_>) -> Option<&str> {
        self.references
            .get(change.id())
            .map(String::as_str)
            .or_else(|| change.needs_decision().then_some(NEEDS_REVIEW))
    }

    /// Review gaps affect the exit code independently of the measured acceptance result.
    pub fn reviews_complete(&self) -> bool {
        self.required_references
            .is_none_or(|(provided, required)| provided == required)
            && self.implementation.as_ref().is_none_or(Review::complete)
    }
}
