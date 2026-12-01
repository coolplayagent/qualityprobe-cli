use std::collections::BTreeSet;

#[derive(Debug, PartialEq, Eq)]
pub struct Specification {
    pub id: String,
    pub expectation: String,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Outcome {
    Pass,
    Fail,
    Ignored,
    NotFound,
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
            || self
                .assertions
                .iter()
                .any(|(_, result)| matches!(result, Outcome::Ignored | Outcome::NotFound))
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
