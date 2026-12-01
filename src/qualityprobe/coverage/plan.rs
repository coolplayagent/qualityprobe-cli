#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Method {
    Example,
    Property,
    Integration,
}

impl Method {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "example" => Ok(Self::Example),
            "property" => Ok(Self::Property),
            "integration" => Ok(Self::Integration),
            _ => Err(format!(
                "unknown test method '{value}', expected example, property or integration"
            )),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Example => "example",
            Self::Property => "property",
            Self::Integration => "integration",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TestCase {
    target: String,
    name: String,
}

impl TestCase {
    pub fn new(target: &str, name: &str) -> Result<Self, String> {
        let label = target
            .strip_prefix("//")
            .and_then(|label| label.split_once(':'));
        let Some((package, rule)) = label else {
            return Err(format!(
                "expected an explicit //package:target label, got '{target}'"
            ));
        };
        if rule.is_empty()
            || matches!(rule, "all" | "all-targets" | "*")
            || target.chars().any(|c| c.is_control() || c.is_whitespace())
            || [package, rule].iter().any(|part| {
                part.contains(':')
                    || part.contains('*')
                    || part
                        .split('/')
                        .any(|piece| matches!(piece, "." | ".." | "..."))
            })
        {
            return Err(format!(
                "expected a single Bazel test target, got '{target}'"
            ));
        }
        if name.is_empty() || name.starts_with('-') || name.chars().any(char::is_control) {
            return Err(format!("invalid Rust test name '{name}'"));
        }
        Ok(Self {
            target: target.to_owned(),
            name: name.to_owned(),
        })
    }

    pub fn target(&self) -> &str {
        &self.target
    }
    pub fn name(&self) -> &str {
        &self.name
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Binding {
    pub spec_id: String,
    pub method: Method,
    pub case: TestCase,
}
