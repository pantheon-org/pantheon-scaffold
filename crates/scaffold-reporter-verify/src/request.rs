//! Checks a request against what the token proved, and builds the comment the receiver reads. The receiver
//! refuses a second report from one repository on one day, and validates the whole report against its project's schema, so this layer only
//! has to make sure that what it forwards is one JSON object that names the proven repository, from a repository the project serves.

use std::fmt;

use serde_json::Value;

use crate::jwt::Claims;
use crate::project::{Project, Reporters};

/// A body longer than this is refused before it is parsed, the same cap as the receiver's.
pub const MAX_BODY_BYTES: usize = 4096;
/// The field a report sets to `true` when a repository that is not public agrees to be named on a public page.
pub const AGREES_FIELD: &str = "name_private_repository";

/// Why a request was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequestError {
    /// The body is over [`MAX_BODY_BYTES`].
    TooLarge,
    /// The body is not one JSON object.
    NotAnObject,
    /// The body's `repository` is not the one the token proved.
    RepositoryMismatch,
    /// The proven owner is not one the verifier serves.
    OwnerNotAllowed,
    /// The repository is not public and its report does not agree to name it.
    NotAgreed,
    /// The body would break out of the comment's code fence.
    Fence,
}

impl fmt::Display for RequestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLarge => "the report is larger than the cap",
            Self::NotAnObject => "the report is not one JSON object",
            Self::RepositoryMismatch => {
                "the report names a different repository than the token proves"
            }
            Self::OwnerNotAllowed => "this repository's owner is not served by the verifier",
            Self::NotAgreed => {
                "this repository is not public and its report does not agree to name it on a public page"
            }
            Self::Fence => "the report holds a code fence",
        })
    }
}

impl std::error::Error for RequestError {}

/// The comment to post for `body` from the repository `claims` proved, when `project` serves it.
///
/// The body is parsed and written out again, so the comment holds the JSON the verifier read and not the bytes it was sent.
///
/// # Errors
///
/// Returns the first rule the request breaks.
pub fn comment(body: &str, claims: &Claims, project: &Project) -> Result<String, RequestError> {
    if body.len() > MAX_BODY_BYTES {
        return Err(RequestError::TooLarge);
    }
    if let Reporters::Owners(owners) = project.reporters
        && !owners.contains(&claims.repository_owner.as_str())
    {
        return Err(RequestError::OwnerNotAllowed);
    }
    let value: Value = serde_json::from_str(body).map_err(|_| RequestError::NotAnObject)?;
    let Some(object) = value.as_object() else {
        return Err(RequestError::NotAnObject);
    };
    if object.get("repository").and_then(Value::as_str) != Some(claims.repository.as_str()) {
        return Err(RequestError::RepositoryMismatch);
    }
    let agrees = object.get(AGREES_FIELD) == Some(&Value::Bool(true));
    if project.reporters == Reporters::Anyone && !claims.public && !agrees {
        return Err(RequestError::NotAgreed);
    }
    let text = serde_json::to_string_pretty(&value).map_err(|_| RequestError::NotAnObject)?;
    if text.contains("```") {
        return Err(RequestError::Fence);
    }
    Ok(format!("Adoption report\n\n```json\n{text}\n```\n"))
}
