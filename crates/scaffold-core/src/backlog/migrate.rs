//! `backlog migrate-status` (#757): moves a repository from a readiness field gate to the native Status gate. Each open
//! work issue whose field reads [`READY`], and whose Status is in the backlog category or unset, moves to the repository's
//! first status in the planned category. Nothing else moves: an issue someone already moved keeps its status, so a second
//! run moves nothing. Without `apply` it only lists what it would move.

use std::io::Write;
use std::path::Path;

use serde_json::Value;

use super::{BACKLOG_CATEGORY, Issue, PLANNED, READY, from_gh, graphql, repository, run as gh};

/// The repository's statuses, in the order GitHub lists them.
const STATUSES: &str = "query($owner: String!, $name: String!) { repository(owner: $owner, name: $name) { \
                        planningStatuses(first: 50) { nodes { id name category { key } } } } }";

/// Sets one issue's Status.
const SET_STATUS: &str = "mutation($issue: ID!, $status: ID!) { setIssueStatus(input: {issueId: $issue, statusId: \
                          $status}) { issue { number } } }";

/// One of the repository's statuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusOption {
    pub id: String,
    pub name: String,
    /// The category key: `backlog`, `planned`, `started` and so on.
    pub key: String,
}

/// One issue to move, from its current Status (none when it has none) to `to`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub number: u64,
    /// The GraphQL node id, which the mutation takes.
    pub id: String,
    pub from: Option<String>,
    pub to: StatusOption,
}

/// What `migrate-status` was asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Migration<'a> {
    /// The readiness field whose `Ready` issues move.
    pub field: &'a str,
    /// Whether to write the moves, rather than list them.
    pub apply: bool,
}

/// The statuses in a `planningStatuses` response. A null list (statuses not enabled) is an empty one.
///
/// # Errors
/// Returns an error when `text` is not JSON.
pub fn parse_statuses(text: &str) -> Result<Vec<StatusOption>, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
    let field = |node: &Value, pointer: &str| {
        node.pointer(pointer)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    Ok(value
        .pointer("/data/repository/planningStatuses/nodes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|node| StatusOption {
            id: field(node, "/id"),
            name: field(node, "/name"),
            key: field(node, "/category/key"),
        })
        .collect())
}

/// The first status in the planned category: where a ready issue moves.
///
/// # Errors
/// Returns an error when the repository has no status in that category.
pub fn target(statuses: &[StatusOption]) -> Result<&StatusOption, String> {
    statuses
        .iter()
        .find(|status| status.key == PLANNED)
        .ok_or_else(|| {
            "the repository has no status in the planned category, so there is nothing to move an issue to".to_owned()
        })
}

/// The moves for `issues`, by issue number: every open work issue whose `field` reads [`READY`] and whose Status is in the
/// backlog category or unset.
pub fn moves(issues: &[Issue], field: &str, to: &StatusOption) -> Vec<Move> {
    let mut moves: Vec<Move> = issues
        .iter()
        .filter(|issue| issue.is_open() && !issue.is_non_work())
        .filter(|issue| issue.selects.get(field).map(String::as_str) == Some(READY))
        .filter(|issue| {
            issue
                .status
                .as_ref()
                .is_none_or(|status| status.key == BACKLOG_CATEGORY)
        })
        .map(|issue| Move {
            number: issue.number,
            id: issue.id.clone(),
            from: issue.status.as_ref().map(|status| status.name.clone()),
            to: to.clone(),
        })
        .collect();
    moves.sort_by_key(|m| m.number);
    moves
}

/// Runs `backlog migrate-status` against the repository `gh` resolves from `root`, through `program`. Returns the exit code:
/// 0 done (or nothing to do), 1 an error, including a refused write, after which a second run moves the rest.
pub fn run(
    migration: &Migration<'_>,
    root: &Path,
    program: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let Migration { field, apply } = *migration;
    let planned = (|| -> Result<Vec<Move>, String> {
        let (owner, name) = repository(root, program)?;
        let issues = from_gh(root, program, &owner, &name)?;
        let statuses = graphql(root, program, STATUSES, (&owner, &name), None)
            .map_err(|e| format!("gh api graphql (statuses): {e}"))?;
        let statuses = parse_statuses(&statuses)?;
        Ok(moves(&issues, field, target(&statuses)?))
    })();
    let moves = match planned {
        Ok(moves) => moves,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            return 1;
        }
    };
    let Some(first) = moves.first() else {
        let _ = writeln!(
            out,
            "nothing to move: no open issue reads {READY} in {field} with a Status in the backlog category or no Status"
        );
        return 0;
    };
    let to = first.to.name.clone();
    for m in &moves {
        let from = m.from.as_deref().unwrap_or("no status");
        if !apply {
            let _ = writeln!(out, "#{} would move: {from} -> {to}", m.number);
            continue;
        }
        let set = gh(
            program,
            root,
            &[
                "api",
                "graphql",
                "-f",
                &format!("query={SET_STATUS}"),
                "-f",
                &format!("issue={}", m.id),
                "-f",
                &format!("status={}", m.to.id),
            ],
        );
        if let Err(message) = set {
            let _ = writeln!(
                err,
                "#{}: could not set the Status: {message}\nthe issues listed above were moved; run it again to move the rest",
                m.number
            );
            return 1;
        }
        let _ = writeln!(out, "#{} moved: {from} -> {to}", m.number);
    }
    let count = moves.len();
    let issues = if count == 1 { "issue" } else { "issues" };
    if apply {
        let _ = writeln!(out, "moved {count} {issues} to {to}");
    } else {
        let _ = writeln!(
            out,
            "{count} {issues} would move to {to}; run it again with --apply to move them"
        );
    }
    0
}
