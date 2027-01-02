//! Why the tracker could not be read, or the backlog page not made or written.

use std::path::PathBuf;

use crate::contract::ContractError;

use super::MAX_PAGES;

/// Why a `backlog` command failed. The message is the one the runner prints.
#[derive(Debug)]
pub enum BacklogError {
    /// The program could not be started.
    Spawn {
        program: String,
        source: std::io::Error,
    },
    /// The program ran and failed; this is what it wrote to stderr.
    Failed {
        stderr: String,
    },
    /// An error of the step it names.
    While {
        step: String,
        source: Box<BacklogError>,
    },
    /// The issues could not be read with `gh`, which a saved payload can stand in for.
    NoTracker(Box<BacklogError>),
    /// `gh repo view` did not answer `owner/name`.
    NotOwnerName {
        answer: String,
    },
    /// A saved payload cannot be read.
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    /// A saved payload is not one of issues.
    Payload {
        path: PathBuf,
        source: Box<BacklogError>,
    },
    NotJson(serde_json::Error),
    NoIssuesPage,
    NoNodes,
    NotAnArray,
    NoNumber,
    NoReferencesPage,
    /// A read that followed [`MAX_PAGES`] pages and still had more.
    TooManyPages {
        of: &'static str,
    },
    NoPlannedStatus,
    PageTooLong {
        characters: usize,
        most: usize,
    },
    /// The answer to creating the page's issue names no number.
    NoIssueNumber {
        endpoint: String,
        answer: String,
    },
    Template(Box<ContractError>),
}

impl BacklogError {
    /// This error, as one of `step`.
    pub(super) fn during(self, step: impl Into<String>) -> Self {
        Self::While {
            step: step.into(),
            source: Box::new(self),
        }
    }
}

impl std::fmt::Display for BacklogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Spawn { program, source } => write!(f, "{program}: {source}"),
            Self::Failed { stderr } => f.write_str(stderr),
            Self::While { step, source } => write!(f, "{step}: {source}"),
            Self::NoTracker(e) => write!(
                f,
                "gh api graphql: {e}\nInstall the GitHub CLI, or save the query's JSON and pass --issues <file>"
            ),
            Self::NotOwnerName { answer } => {
                write!(f, "gh repo view: expected owner/name, got {answer:?}")
            }
            Self::Read { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Payload { path, source } => write!(f, "{}: {source}", path.display()),
            Self::NotJson(e) => write!(f, "not JSON: {e}"),
            Self::NoIssuesPage => {
                f.write_str("expected a GraphQL payload with data.repository.issues")
            }
            Self::NoNodes => f.write_str("the GraphQL page has no nodes array"),
            Self::NotAnArray => {
                f.write_str("expected a JSON array of issues, as `gh api graphql` prints")
            }
            Self::NoNumber => f.write_str("an entry has no integer `number`"),
            Self::NoReferencesPage => f.write_str(
                "references: expected a GraphQL payload with data.repository.issues",
            ),
            Self::TooManyPages { of } => write!(
                f,
                "gh api graphql: more than {MAX_PAGES} pages of {of}, so the read was stopped rather than left to run on"
            ),
            Self::NoPlannedStatus => f.write_str(
                "the repository has no status in the planned category, so there is nothing to move an issue to",
            ),
            Self::PageTooLong { characters, most } => write!(
                f,
                "the page is {characters} characters, more than the {most} GitHub accepts in an issue body"
            ),
            Self::NoIssueNumber { endpoint, answer } => write!(
                f,
                "gh api POST {endpoint}: expected the new issue's number, got {answer:?}"
            ),
            Self::Template(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for BacklogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Spawn { source, .. } | Self::Read { source, .. } => Some(source),
            Self::While { source, .. } | Self::Payload { source, .. } => Some(source.as_ref()),
            Self::NoTracker(e) => Some(e.as_ref()),
            Self::NotJson(e) => Some(e),
            Self::Template(e) => Some(e.as_ref()),
            Self::Failed { .. }
            | Self::NotOwnerName { .. }
            | Self::NoIssuesPage
            | Self::NoNodes
            | Self::NotAnArray
            | Self::NoNumber
            | Self::NoReferencesPage
            | Self::TooManyPages { .. }
            | Self::NoPlannedStatus
            | Self::PageTooLong { .. }
            | Self::NoIssueNumber { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    #[test]
    fn a_wrapped_error_is_the_source() {
        let spawn = BacklogError::Spawn {
            program: "gh".into(),
            source: std::io::Error::other("boom"),
        };
        assert_eq!(spawn.source().unwrap().to_string(), "boom");
        let during = spawn.during("gh repo view");
        assert_eq!(during.to_string(), "gh repo view: gh: boom");
        assert_eq!(during.source().unwrap().to_string(), "gh: boom");
        let tracker = BacklogError::NoTracker(Box::new(during));
        assert!(tracker.source().is_some());
        let read = BacklogError::Read {
            path: "a".into(),
            source: std::io::Error::other("gone"),
        };
        assert_eq!(read.source().unwrap().to_string(), "gone");
        let payload = BacklogError::Payload {
            path: "a".into(),
            source: Box::new(BacklogError::NoNodes),
        };
        assert!(payload.source().is_some());
        let json = serde_json::from_str::<u8>("x").unwrap_err();
        assert!(BacklogError::NotJson(json).source().is_some());
        let template = crate::template::render("t", "{{", &serde_json::Map::new()).unwrap_err();
        assert!(
            BacklogError::Template(Box::new(template))
                .source()
                .is_some()
        );
        assert!(BacklogError::NoNumber.source().is_none());
    }
}
