//! The readiness gate (#684, ADR-0060). With a field named (`--readiness Readiness`), only an open issue whose value of
//! that single-select issue field is [`READY`] is ranked; every other open issue that no earlier section claims waits
//! under "Needs review". Without one the page is what it always was.

use super::Issue;

/// The value that lets an issue be ranked: the review passed it, or a person set it.
pub const READY: &str = "Ready";
/// The value of an issue that waits for review or for a person.
pub const BACKLOG: &str = "Backlog";
/// The values the gate knows. Any other is reported by `backlog check`, so a renamed option is not silently unranked.
pub const READINESS: [&str; 2] = [BACKLOG, READY];

/// Whether the page ranks every open issue or only the ready ones.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Gate {
    /// Every open issue that no earlier section claims is ranked.
    #[default]
    Off,
    /// Only an issue whose value of the named field is [`READY`] is ranked.
    Field(String),
}

impl From<Option<String>> for Gate {
    fn from(field: Option<String>) -> Self {
        field.map_or(Self::Off, Self::Field)
    }
}

impl Gate {
    /// The field the gate reads, when there is one.
    pub fn field(&self) -> Option<&str> {
        match self {
            Self::Off => None,
            Self::Field(field) => Some(field),
        }
    }

    /// Whether `issue` may be ranked.
    pub fn admits(&self, issue: &Issue) -> bool {
        match self {
            Self::Off => true,
            Self::Field(field) => issue.selects.get(field).map(String::as_str) == Some(READY),
        }
    }

    /// A warning when no issue in `issues` carries a value for the gated field: a misspelt or missing field leaves every
    /// open issue waiting under "Needs review", and the field list itself is not readable with a workflow token.
    pub fn unseen(&self, issues: &[Issue]) -> Option<String> {
        let field = self.field()?;
        (!issues.iter().any(|issue| issue.selects.contains_key(field))).then(|| {
            format!(
                "warning: no issue carries a value for the {field} field, so every open issue waits under Needs review; check the field name"
            )
        })
    }

    /// A value of the gated field that is neither [`BACKLOG`] nor [`READY`], as a sentence.
    pub fn unknown(&self, issue: &Issue) -> Option<String> {
        let field = self.field()?;
        let value = issue.selects.get(field)?;
        (!READINESS.contains(&value.as_str()))
            .then(|| format!("{field} {value:?} is not {BACKLOG} or {READY}"))
    }
}
