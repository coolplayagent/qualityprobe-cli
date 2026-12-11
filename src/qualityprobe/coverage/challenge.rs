//! Run one frozen acceptance test against two locally supplied implementations.
use crate::audit::{capture, digest, RunInputs};
use crate::domain::{Binding, Entry, Outcome, Report, Specification, Status};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

pub struct Comparison {
    before: Report,
    after: Report,
    target: usize,
    preserved: Vec<usize>,
    pub directory: PathBuf,
}

impl Comparison {
    fn entries(&self, index: usize) -> (&Entry, &Entry) {
        (&self.before.entries[index], &self.after.entries[index])
    }

    pub fn target(&self) -> (&Entry, &Entry) {
        self.entries(self.target)
    }

    pub fn preserved(&self) -> impl Iterator<Item = (&Entry, &Entry, bool)> {
        self.preserved.iter().map(|&index| {
            let (before, after) = self.entries(index);
            let passed = before.status() == Status::Pass && before.assertions == after.assertions;
            (before, after, passed)
        })
    }

    pub fn distinguished(&self) -> bool {
        let (before, after) = self.target();
        before.status() == Status::Fail
            && after.status() == Status::Pass
            && before.assertions.len() == after.assertions.len()
            && before.assertions.iter().all(|(name, outcome)| {
                matches!(outcome, Outcome::Fail | Outcome::Pass)
                    && after.assertions.contains(&(name.clone(), Outcome::Pass))
            })
    }
}

fn fingerprint(path: &Path) -> Result<String, String> {
    if !path.is_file() {
        return Err(format!("expected a target file: {}", path.display()));
    }
    let mut file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut hash = Sha256::new();
    std::io::copy(&mut file, &mut hash).map_err(|e| e.to_string())?;
    Ok(format!("{:x}", hash.finalize()))
}

pub fn run(
    artifacts: &Path,
    specs: Vec<Specification>,
    id: &str,
    preserve: &[&str],
    test: &Path,
    before: &Path,
    after: &Path,
) -> Result<Comparison, String> {
    // Keep both complete design snapshots, including specifications outside this experiment.
    let confirmed = |id: &str| {
        let index = specs
            .iter()
            .position(|s| s.id == id)
            .ok_or_else(|| format!("unknown specification {id}"))?;
        if specs[index].pending() {
            return Err(format!("cannot challenge pending specification {id}"));
        }
        Ok(index)
    };
    let target = confirmed(id)?;
    let mut preserved = Vec::new();
    for &keep in preserve {
        if keep == id {
            return Err(format!(
                "specification {id} cannot be both changed and preserved"
            ));
        }
        let index = confirmed(keep)?;
        if !preserved.contains(&index) {
            preserved.push(index);
        }
    }
    let before = before
        .canonicalize()
        .map_err(|e| format!("{}: {e}", before.display()))?;
    let after = after
        .canonicalize()
        .map_err(|e| format!("{}: {e}", after.display()))?;
    let revisions = [fingerprint(&before)?, fingerprint(&after)?];
    if revisions[0] == revisions[1] {
        return Err("before and after target files have identical contents".into());
    }
    let source = fs::read(test).map_err(|e| format!("{}: {e}", test.display()))?;
    let test_digest = digest(&source);
    let parent = artifacts.join("challenges");
    fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
    let experiment = tempfile::Builder::new()
        .prefix("challenge-")
        .tempdir_in(parent)
        .map_err(|e| e.to_string())?;
    let frozen = experiment.path().join("test_witness.py");
    fs::write(&frozen, &source).map_err(|e| e.to_string())?;
    let evaluate = |phase, target: &Path, revision: &str| -> Result<Report, String> {
        let dir = experiment.path().join(phase);
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let inputs = RunInputs {
            artifacts,
            tests: Some(&frozen),
            native: &[],
            revision,
            binding: Binding::Single,
            target: Some(target),
        };
        let (report, _) = capture(specs.clone(), &dir, &inputs)?;
        if fingerprint(target)? != revision || fingerprint(&frozen)? != test_digest {
            return Err(format!(
                "{phase}: target or frozen test changed during execution"
            ));
        }
        Ok(report)
    };
    let before = evaluate("before", &before, &revisions[0])?;
    let after = evaluate("after", &after, &revisions[1])?;
    Ok(Comparison {
        before,
        after,
        target,
        preserved,
        directory: experiment.keep(),
    })
}
