//! Persist a run's source inventory and verify every byte used for replay.
use super::{contents, digest, file_digest, parent_dir, push_row, rows, write_atomic};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

const INDEX: &str = "run\tsources_sha256";
const SOURCES: &str = "file\tsha256";

pub(crate) fn write_index(root: &Path, run: &str, seal: &str) -> Result<(), String> {
    write_atomic(
        &root.join("evidence.tsv"),
        &format!("{INDEX}\n{run}\t{seal}\n"),
    )
}

/// A fixed index points to its own directory. A workspace index points to one run below it.
pub(crate) fn read_index(evidence: &Path) -> Result<(PathBuf, String), String> {
    let text = contents(evidence)?;
    let entries = rows(evidence, &text, Some(INDEX), |fields: [&str; 2]| Ok(fields))?;
    let [[run, seal]] = entries.as_slice() else {
        return Err("expected exactly one archived run".into());
    };
    let root = parent_dir(evidence);
    let directory = if *run == "." {
        root.to_owned()
    } else {
        let mut parts = Path::new(run).components();
        match (parts.next(), parts.next(), parts.next()) {
            (Some(Component::Normal(runs)), Some(Component::Normal(id)), None)
                if runs == "runs" && id.as_encoded_bytes().starts_with(b"run-") =>
            {
                root.join(run)
            }
            _ => return Err("expected a relative archived run path".into()),
        }
    };
    Ok((directory, (*seal).to_owned()))
}

pub(crate) struct Sources<'a> {
    dir: &'a Path,
    checksums: BTreeMap<String, String>,
}

impl<'a> Sources<'a> {
    pub fn new(dir: &'a Path) -> Self {
        Self {
            dir,
            checksums: BTreeMap::new(),
        }
    }

    pub fn write(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        fs::write(self.dir.join(name), bytes).map_err(|e| format!("{name}: {e}"))?;
        self.checksums.insert(name.into(), digest(bytes));
        Ok(())
    }

    /// The external pytest collector has already written this file.
    pub fn include(&mut self, name: &str) -> Result<(), String> {
        self.checksums
            .insert(name.into(), file_digest(&self.dir.join(name))?);
        Ok(())
    }

    pub fn seal(self) -> Result<String, String> {
        let mut sources = format!("{SOURCES}\n");
        for (name, checksum) in self.checksums {
            push_row(&mut sources, [&name, &checksum]);
        }
        write_atomic(&self.dir.join("sources.tsv"), &sources)?;
        Ok(digest(sources.as_bytes()))
    }

    pub fn open(dir: &'a Path, seal: &str) -> Result<Self, String> {
        let path = dir.join("sources.tsv");
        let sources = contents(&path)?;
        if digest(sources.as_bytes()) != seal {
            return Err("run source inventory checksum mismatch".into());
        }
        let mut inventory = Self::new(dir);
        for [name, hash] in rows(&path, &sources, Some(SOURCES), Ok)? {
            if Path::new(name).file_name() != Some(name.as_ref()) {
                return Err("invalid run source path".into());
            }
            if inventory
                .checksums
                .insert(name.into(), hash.into())
                .is_some()
            {
                return Err("duplicate run source".into());
            }
        }
        Ok(inventory)
    }

    pub fn checksum(&self, name: &str) -> Option<&str> {
        self.checksums.get(name).map(String::as_str)
    }

    /// Consume a metadata entry exactly once. Unclaimed entries must be execution evidence.
    pub fn take_text(&mut self, name: &str) -> Result<Option<String>, String> {
        self.checksums
            .remove(name)
            .map(|hash| checked_text(self.dir, name, &hash))
            .transpose()
    }

    pub fn read_reports(
        self,
        mut import: impl FnMut(&str, &str) -> Result<(), String>,
    ) -> Result<(), String> {
        let pytest = self.checksums.contains_key("pytest.xml");
        if self.checksums.contains_key("pytest.log") != pytest {
            return Err("incomplete pytest evidence".into());
        }
        if self.checksums.contains_key("witness-test.py") && !pytest {
            return Err("missing execution evidence for archived witness test".into());
        }
        // Stream logs and witnesses. Each XML parser sees the very bytes we checked,
        // and those bytes are dropped before the next shard is read.
        for (name, hash) in self.checksums {
            if matches!(name.as_str(), "pytest.log" | "witness-test.py") {
                if file_digest(&self.dir.join(&name))? != hash {
                    return Err(format!("{name}: run source checksum mismatch"));
                }
                continue;
            }
            if name != "pytest.xml" && !(name.starts_with("native-") && name.ends_with(".xml")) {
                return Err(format!("unexpected run source {name}"));
            }
            let xml = checked_text(self.dir, &name, &hash)?;
            import(&name, &xml).map_err(|e| format!("{name}: {e}"))?;
        }
        Ok(())
    }
}

fn checked_text(dir: &Path, name: &str, expected: &str) -> Result<String, String> {
    let bytes = fs::read(dir.join(name)).map_err(|e| format!("{name}: {e}"))?;
    if digest(&bytes) != expected {
        return Err(format!("{name}: run source checksum mismatch"));
    }
    String::from_utf8(bytes).map_err(|e| format!("{name}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_resolves_only_one_fixed_or_workspace_run() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("evidence.tsv");
        for (run, expected) in [
            (".", root.path().to_owned()),
            ("runs/run-demo", root.path().join("runs/run-demo")),
        ] {
            write_index(root.path(), run, "digest").unwrap();
            assert_eq!(read_index(&file).unwrap(), (expected, "digest".into()));
        }
        for run in [
            "..",
            "run-demo",
            "runs/demo",
            "runs/../run-demo",
            "runs/run-demo/extra",
            "/runs/run-demo",
        ] {
            write_index(root.path(), run, "digest").unwrap();
            assert_eq!(
                read_index(&file).unwrap_err(),
                "expected a relative archived run path",
                "{run}"
            );
        }
        for rows in ["", ".\ta\n.\tb\n"] {
            fs::write(&file, format!("{INDEX}\n{rows}")).unwrap();
            assert_eq!(
                read_index(&file).unwrap_err(),
                "expected exactly one archived run"
            );
        }
    }

    #[test]
    fn inventory_rejects_duplicate_and_nonlocal_entries_even_with_a_matching_seal() {
        let root = tempfile::tempdir().unwrap();
        for (names, error) in [
            ("a\tx\na\ty", "duplicate run source"),
            ("../a\tx", "invalid run source path"),
            ("dir/a\tx", "invalid run source path"),
            ("./a\tx", "invalid run source path"),
        ] {
            let text = format!("{SOURCES}\n{names}\n");
            fs::write(root.path().join("sources.tsv"), &text).unwrap();
            let result = Sources::open(root.path(), &digest(text.as_bytes()));
            assert_eq!(result.err().as_deref(), Some(error), "{names}");
        }
    }

    #[test]
    fn incomplete_pytest_sources_are_rejected_before_import() {
        let root = tempfile::tempdir().unwrap();
        for (name, error) in [
            ("pytest.xml", "incomplete pytest evidence"),
            ("pytest.log", "incomplete pytest evidence"),
            (
                "witness-test.py",
                "missing execution evidence for archived witness test",
            ),
            ("unknown.xml", "unexpected run source unknown.xml"),
        ] {
            let mut writer = Sources::new(root.path());
            writer.write(name, b"content").unwrap();
            let seal = writer.seal().unwrap();
            let sources = Sources::open(root.path(), &seal).unwrap();
            let result = sources.read_reports(|_, _| panic!("unexpected XML import"));
            assert_eq!(result.unwrap_err(), error);
        }
    }
}
