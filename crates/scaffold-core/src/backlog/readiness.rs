//! The readiness gate. With `--gate status` (#757) only an open issue whose native Status is in the planned or started
//! category is ranked. With a field named (`--readiness Readiness`, #684, ADR-0060, deprecated) only an open issue whose
//! value of that single-select issue field is [`READY`] is ranked. Every other open issue that no earlier section claims
//! waits under "Needs review". Without either the page is what it always was.

use std::str::FromStr;

use super::Issue;

/// The value that lets an issue be ranked under a field gate: the review passed it, or a person set it.
pub const READY: &str = "Ready";
/// The value of an issue that waits for review or for a person under a field gate.
pub const BACKLOG: &str = "Backlog";
/// The values a field gate knows. Any other is reported by `backlog check`, so a renamed option is not silently unranked.
pub const READINESS: [&str; 2] = [BACKLOG, READY];

/// The category key of a status that waits to be picked up: `Draft` and `Backlog` by default.
pub const BACKLOG_CATEGORY: &str = "backlog";
/// The category key of a status that is ready to be picked up: `Todo` by default.
pub const PLANNED: &str = "planned";
/// The category key of a status that is being worked: `In progress` and `In review` by default.
pub const STARTED: &str = "started";
/// The category keys GitHub gives a native Status. Any other is reported by `backlog check`.
pub const CATEGORIES: [&str; 6] = [
    BACKLOG_CATEGORY,
    PLANNED,
    STARTED,
    "completed",
    "not_planned",
    "duplicate",
];

/// An issue's native Status: its name, which a repository may rename, and its category key, which the gate reads.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Status {
    pub name: String,
    pub key: String,
}

/// Whether the page ranks every open issue or only the ready ones.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Gate {
    /// Every open issue that no earlier section claims is ranked.
    #[default]
    Off,
    /// Only an issue whose native Status is in the [`PLANNED`] or [`STARTED`] category is ranked.
    Status,
    /// Only an issue whose value of the named field is [`READY`] is ranked. Deprecated in favour of [`Gate::Status`].
    Field(String),
}

/// The value `--gate` takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateName {
    /// The native issue Status.
    Status,
}

/// A `--gate` value that names no gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownGate {
    pub value: String,
}

impl std::fmt::Display for UnknownGate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "--gate must be status, not {:?}", self.value)
    }
}

impl std::error::Error for UnknownGate {}

/// `--gate` and `--readiness` were both given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BothGates;

impl std::fmt::Display for BothGates {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("give --gate or --readiness, not both")
    }
}

impl std::error::Error for BothGates {}

impl FromStr for GateName {
    type Err = UnknownGate;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "status" => Ok(Self::Status),
            other => Err(UnknownGate {
                value: other.to_owned(),
            }),
        }
    }
}

impl From<Option<String>> for Gate {
    fn from(field: Option<String>) -> Self {
        field.map_or(Self::Off, Self::Field)
    }
}

impl Gate {
    /// The gate `--gate` and `--readiness` ask for.
    ///
    /// # Errors
    /// Returns a usage error when both are given.
    pub fn choose(gate: Option<GateName>, readiness: Option<String>) -> Result<Self, BothGates> {
        match (gate, readiness) {
            (Some(_), Some(_)) => Err(BothGates),
            (Some(GateName::Status), None) => Ok(Self::Status),
            (None, readiness) => Ok(readiness.into()),
        }
    }

    /// The field a field gate reads, when there is one.
    pub fn field(&self) -> Option<&str> {
        match self {
            Self::Off | Self::Status => None,
            Self::Field(field) => Some(field),
        }
    }

    /// Whether `issue` may be ranked.
    pub fn admits(&self, issue: &Issue) -> bool {
        match self {
            Self::Off => true,
            Self::Status => issue
                .status
                .as_ref()
                .is_some_and(|status| [PLANNED, STARTED].contains(&status.key.as_str())),
            Self::Field(field) => issue.selects.get(field).map(String::as_str) == Some(READY),
        }
    }

    /// The sentence the page's "Needs review" section opens with, when there is a gate.
    pub fn rule(&self) -> Option<String> {
        match self {
            Self::Off => None,
            Self::Status => Some(
                "The issue's Status is not in the planned or started category (`Todo`, `In progress` or `In review` by \
                 default): the issue review has not passed the issue, or no person has moved it. Only those issues are \
                 ranked below."
                    .to_owned(),
            ),
            Self::Field(field) => Some(format!(
                "`{field}` is not `{READY}`: the issue review has not passed the issue, or no person has set it. Only \
                 `{READY}` issues are ranked below."
            )),
        }
    }

    /// A warning when no issue in `issues` carries what the gate reads: a misspelt field, or statuses not enabled, leaves
    /// every open issue waiting under "Needs review", and a workflow token cannot list the fields to check the name.
    pub fn unseen(&self, issues: &[Issue]) -> Option<String> {
        match self {
            Self::Off => None,
            Self::Status => issues.iter().all(|issue| issue.status.is_none()).then(|| {
                "warning: no issue carries a native Status, so every open issue waits under Needs review; check that \
                 issue statuses are enabled for the repository"
                    .to_owned()
            }),
            Self::Field(field) => {
                (!issues.iter().any(|issue| issue.selects.contains_key(field))).then(|| {
                    format!(
                        "warning: no issue carries a value for the {field} field, so every open issue waits under Needs review; check the field name"
                    )
                })
            }
        }
    }

    /// What the gate reads on `issue` when it is a value the gate does not know, as a sentence.
    pub fn unknown(&self, issue: &Issue) -> Option<String> {
        match self {
            Self::Off => None,
            Self::Status => {
                let status = issue.status.as_ref()?;
                (!CATEGORIES.contains(&status.key.as_str())).then(|| {
                    format!(
                        "Status {:?} has the category key {:?}, which the gate does not know",
                        status.name, status.key
                    )
                })
            }
            Self::Field(field) => {
                let value = issue.selects.get(field)?;
                (!READINESS.contains(&value.as_str()))
                    .then(|| format!("{field} {value:?} is not {BACKLOG} or {READY}"))
            }
        }
    }
}
