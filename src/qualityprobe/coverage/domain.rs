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
    NotFound,
    Unrecorded,
}

impl Outcome {
    pub fn name(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::Ignored => "ignored",
            Self::NotFound => "not-found",
            Self::Unrecorded => "unrecorded",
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
    pub fn status(&self) -> Status {
        if self
            .assertions
            .iter()
            .any(|(_, result)| *result == Outcome::Fail)
        {
            return Status::Fail;
        }
        if self.assertions.is_empty()
            || self.assertions.iter().any(|(_, result)| {
                matches!(
                    result,
                    Outcome::Ignored | Outcome::NotFound | Outcome::Unrecorded
                )
            })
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
    pub fn covered(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.status() == Status::Pass)
            .count()
    }
}
