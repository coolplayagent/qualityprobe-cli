//! Specification identities, evidence and the rules for evaluating them.
mod assessment;
pub(crate) mod changes;
pub(crate) mod plan;
#[cfg(test)]
mod tests;

pub(crate) use assessment::Assessment;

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

impl Specification {
    pub fn pending(&self) -> bool {
        self.source.is_some() && (self.id.ends_with("-Q") || self.expectation.contains("【待定"))
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Binding {
    #[default]
    Single,
    Shared,
}

impl Binding {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "single" => Ok(Self::Single),
            "shared" => Ok(Self::Shared),
            _ => Err("expected binding 'single' or 'shared'".into()),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::Shared => "shared",
        }
    }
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

/// Details for one pytest node. Samples never create additional bindings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Property {
    pub name: String,
    pub checked: usize,
    pub unchecked: usize,
    pub first_unchecked: Option<String>,
    pub examples: Vec<RequiredExample>,
    pub counterexamples: Vec<Counterexample>,
    pub rechecked: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequiredExample {
    pub label: String,
    pub input: String,
    pub status: Status,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Counterexample {
    pub input: String,
    pub assertion: String,
    /// Opaque, lossless generated arguments. Display text is never executed.
    pub arguments: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    pub spec: Specification,
    /// Sorted and de-duplicated by Assessment after the last shard.
    pub assertions: Vec<(String, Outcome)>,
    pub absent: Vec<String>,
    pub properties: Vec<Property>,
}

impl Entry {
    pub fn pending(&self) -> bool {
        self.spec.pending()
    }

    pub fn reached(&self) -> bool {
        self.assertions
            .iter()
            .any(|(_, result)| matches!(result, Outcome::Pass | Outcome::Fail))
    }

    pub fn status(&self) -> Status {
        let mut incomplete = !self.absent.is_empty() || self.assertions.is_empty();
        for (_, outcome) in &self.assertions {
            match outcome {
                Outcome::Fail => return Status::Fail,
                Outcome::Ignored | Outcome::Error => incomplete = true,
                Outcome::Pass => {}
            }
        }
        if incomplete {
            Status::Missing
        } else {
            Status::Pass
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    pub entries: Vec<Entry>,
    pub binding: Option<Binding>,
    pub required_bindings: Option<(usize, usize)>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub confirmed: usize,
    pub covered: usize,
    pub reached: usize,
}

impl Totals {
    pub fn complete(&self) -> bool {
        self.confirmed > 0 && self.covered == self.confirmed
    }
}

impl Report {
    pub fn totals(&self) -> Totals {
        let mut totals = Totals::default();
        for entry in &self.entries {
            if !entry.pending() {
                totals.confirmed += 1;
                totals.covered += usize::from(entry.status() == Status::Pass);
                totals.reached += usize::from(entry.reached());
            }
        }
        totals
    }
}
