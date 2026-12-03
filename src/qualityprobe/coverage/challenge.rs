//! Run one frozen acceptance test against two locally supplied implementations.
use crate::audit::{capture, digest, RunInputs};
use crate::domain::{Binding, Entry, Outcome, Specification, Status};
use crate::infrastructure::WORKSPACE;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

pub struct Comparison {
    pub before: Entry,
    pub after: Entry,
    pub directory: PathBuf,
}

impl Comparison {
    pub fn distinguished(&self) -> bool {
        let before = &self.before.assertions;
        let after = &self.after.assertions;
        self.before.status() == Status::Fail
            && self.after.status() == Status::Pass
            && before.len() == after.len()
            && before.iter().all(|(name, outcome)| {
                matches!(outcome, Outcome::Fail | Outcome::Pass)
                    && after.contains(&(name.clone(), Outcome::Pass))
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
    specs: Vec<Specification>,
    id: &str,
    test: &Path,
    before: &Path,
    after: &Path,
) -> Result<Comparison, String> {
    // Keep both complete design snapshots, including specifications outside this experiment.
    let index = specs
        .iter()
        .position(|s| s.id == id)
        .ok_or_else(|| format!("unknown specification {id}"))?;
    if specs[index].pending() {
        return Err(format!("cannot challenge pending specification {id}"));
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
    let parent = Path::new(WORKSPACE).join("challenges");
    fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
    let experiment = tempfile::Builder::new()
        .prefix("challenge-")
        .tempdir_in(parent)
        .map_err(|e| e.to_string())?;
    let frozen = experiment.path().join("test_witness.py");
    fs::write(&frozen, &source).map_err(|e| e.to_string())?;
    let evaluate = |phase, target: &Path, revision: &str| -> Result<Entry, String> {
        let dir = experiment.path().join(phase);
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let inputs = RunInputs {
            tests: Some(&frozen),
            native: &[],
            revision,
            binding: Binding::Single,
            target: Some(target),
        };
        let (mut report, _) = capture(specs.clone(), &dir, &inputs)?;
        if fingerprint(target)? != revision || fingerprint(&frozen)? != test_digest {
            return Err(format!(
                "{phase}: target or frozen test changed during execution"
            ));
        }
        Ok(report.entries.remove(index))
    };
    let before = evaluate("before", &before, &revisions[0])?;
    let after = evaluate("after", &after, &revisions[1])?;
    Ok(Comparison {
        before,
        after,
        directory: experiment.keep(),
    })
}
