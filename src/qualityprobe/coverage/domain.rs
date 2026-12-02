use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub document: String,
    pub section: String,
    pub module: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Specification {
    pub id: String,
    pub expectation: String,
    pub source: Option<Source>,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Outcome {
    Pass,
    Fail,
    Ignored,
    Error,
}

impl Outcome {
    pub fn name(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::Ignored => "ignored",
            Self::Error => "error",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Evidence {
    pub spec_id: String,
    pub assertion: String,
    pub outcome: Outcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pass,
    Fail,
    Missing,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    pub spec: Specification,
    pub assertions: BTreeSet<(String, Outcome)>,
}

impl Entry {
    pub fn pending(&self) -> bool {
        self.spec.source.is_some()
            && (self.spec.id.ends_with("-Q") || self.spec.expectation.contains("【待定"))
    }

    pub fn reached(&self) -> bool {
        self.assertions
            .iter()
            .any(|(_, result)| matches!(result, Outcome::Pass | Outcome::Fail))
    }

    pub fn status(&self) -> Status {
        if self
            .assertions
            .iter()
            .any(|(_, result)| *result == Outcome::Fail)
        {
            return Status::Fail;
        }
        if self.assertions.is_empty()
            || self
                .assertions
                .iter()
                .any(|(_, result)| matches!(result, Outcome::Ignored | Outcome::Error))
        {
            return Status::Missing;
        }
        Status::Pass
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    pub entries: Vec<Entry>,
}

impl Report {
    pub fn confirmed(&self) -> usize {
        self.entries.iter().filter(|entry| !entry.pending()).count()
    }

    pub fn reached(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| !entry.pending() && entry.reached())
            .count()
    }

    pub fn covered(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| !entry.pending() && entry.status() == Status::Pass)
            .count()
    }
}
