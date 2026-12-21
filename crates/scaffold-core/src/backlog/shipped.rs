//! Which open issues look shipped: a merged pull request said `Refs #N` for a Task (or any type but a Feature) and listed
//! no remaining work, every acceptance checkbox is ticked, or every sub-issue of a Feature is closed. The page lists them
//! under "Possibly shipped" for a person to close; nothing here closes or labels an issue.
//!
//! A pull request counts only when its description names the issue as `Refs #N` or with a closing keyword, the grammar of
//! the `pr-issue` Builtin's `check-pr-issue.sh`: a changelog that mentions `#N` (release-please's release pull request)
//! names nothing. HTML comments and fenced code are read as nothing, so the template's commented examples never count,
//! and `OWNER/REPO#N` is another repository's issue.

use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::{ACCEPTANCE, FEATURE, Issue, is_checkbox, section_lines};

/// The references of the open issues: the pull requests that mention each one, newest first, and its sub-issue counts.
/// Closed issues are not read, so the cost grows with the open backlog only. `$after` is the cursor of the next page.
pub const SHIPPED_QUERY: &str = r#"query($owner: String!, $name: String!, $after: String) {
  repository(owner: $owner, name: $name) {
    issues(first: 100, after: $after, states: [OPEN], orderBy: {field: CREATED_AT, direction: ASC}) {
      pageInfo { hasNextPage endCursor }
      nodes {
        number
        subIssuesSummary { total completed }
        timelineItems(itemTypes: [CROSS_REFERENCED_EVENT], last: 50) { nodes {
          ... on CrossReferencedEvent {
            isCrossRepository
            source { __typename ... on PullRequest { number state merged body } }
          }
        } }
      }
    }
  }
}"#;

/// A closing keyword or `Refs`, an optional colon, an optional `OWNER/REPO` prefix, then `#N`, as `check-pr-issue.sh`
/// reads them.
static REFERENCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(clos(?:e|es|ed)|fix(?:es|ed)?|resolv(?:e|es|ed)|refs?)[[:space:]]*:?[[:space:]]*([[:alnum:]_.-]+/[[:alnum:]_.-]+)?#([0-9]+)\b")
        .expect("the reference pattern is a valid regular expression")
});

/// How a pull request's description names an issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Naming {
    /// `Closes`, `Fixes` or `Resolves`, in any inflection: merging closes the issue.
    Closing,
    /// `Refs` or `Ref`: one part of the issue.
    Refs,
}

/// Why an open issue looks shipped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shipped {
    /// Merged pull requests that said `Refs` for it and listed no remaining work.
    Merged(Vec<u64>),
    /// Every acceptance checkbox is ticked.
    Ticked,
    /// A Feature whose sub-issues, this many, are all closed.
    SubIssues(u64),
}

/// The reasons `issue` looks shipped, in the order the page names them. A Feature is judged by its sub-issues and its
/// boxes, not by a merged `Refs`: a Feature is finished in parts.
pub fn shipped(issue: &Issue) -> Vec<Shipped> {
    let feature = issue.kind.as_deref() == Some(FEATURE);
    let mut reasons = Vec::new();
    if !feature && !issue.merged_refs.is_empty() {
        reasons.push(Shipped::Merged(issue.merged_refs.clone()));
    }
    if issue.ticked {
        reasons.push(Shipped::Ticked);
    }
    if feature && issue.sub_issues > 0 && issue.open_sub_issues == 0 {
        reasons.push(Shipped::SubIssues(issue.sub_issues));
    }
    reasons
}

/// The reasons as one table cell: `merged #60, #61; every acceptance box ticked`.
pub fn shipped_reason(issue: &Issue) -> String {
    shipped(issue)
        .iter()
        .map(|reason| match reason {
            Shipped::Merged(numbers) => format!(
                "merged {}",
                numbers
                    .iter()
                    .map(|n| format!("#{n}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Shipped::Ticked => "every acceptance box ticked".to_owned(),
            Shipped::SubIssues(1) => "all 1 sub-issue closed".to_owned(),
            Shipped::SubIssues(n) => format!("all {n} sub-issues closed"),
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// Reads one node's sub-issue counts and cross-references into `issue`: a merged pull request of this repository that
/// says `Refs` and lists no remaining work goes to `merged_refs`, an open one that names the issue to `pull_requests`.
/// A node without the fields (an older saved payload) changes nothing.
pub(super) fn read_references(entry: &Value, issue: &mut Issue) {
    let count = |pointer: &str| entry.pointer(pointer).and_then(Value::as_u64).unwrap_or(0);
    if entry.get("subIssuesSummary").is_some() {
        issue.sub_issues = count("/subIssuesSummary/total");
        issue.open_sub_issues = issue
            .sub_issues
            .saturating_sub(count("/subIssuesSummary/completed"));
    }
    for event in entry
        .pointer("/timelineItems/nodes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if event.get("isCrossRepository").and_then(Value::as_bool) != Some(false) {
            continue;
        }
        let Some(source) = event.get("source") else {
            continue;
        };
        if source.get("__typename").and_then(Value::as_str) != Some("PullRequest") {
            continue;
        }
        let Some(number) = source.get("number").and_then(Value::as_u64) else {
            continue;
        };
        let body = prose(
            source
                .get("body")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        );
        let Some(naming) = naming(&body, issue.number) else {
            continue;
        };
        let target = match (source.get("state").and_then(Value::as_str), naming) {
            (Some("OPEN"), _) => &mut issue.pull_requests,
            (Some("MERGED"), Naming::Refs) if !has_remaining(&body) => &mut issue.merged_refs,
            _ => continue,
        };
        if !target.contains(&number) {
            target.push(number);
        }
    }
}

/// Whether the acceptance criteria hold at least one checkbox and every one is ticked. Checkboxes in an HTML comment or
/// in fenced code are examples, not criteria.
pub(super) fn all_ticked(body: &str) -> bool {
    let body = prose(body);
    let Some(lines) = section_lines(&body, ACCEPTANCE) else {
        return false;
    };
    let boxes: Vec<&&str> = lines.iter().filter(|line| is_checkbox(line)).collect();
    !boxes.is_empty() && boxes.iter().all(|line| !line[2..].starts_with("[ ]"))
}

/// How `body` names issue `number` of this repository: a closing keyword wins over `Refs`, and a reference with an
/// `OWNER/REPO` prefix is another repository's.
fn naming(body: &str, number: u64) -> Option<Naming> {
    let mut found = None;
    for reference in REFERENCE.captures_iter(body) {
        if reference.get(2).is_some()
            || reference
                .get(3)
                .and_then(|n| n.as_str().parse::<u64>().ok())
                != Some(number)
        {
            continue;
        }
        let keyword = reference
            .get(1)
            .map_or("", |k| k.as_str())
            .to_ascii_lowercase();
        if keyword.starts_with("ref") {
            found.get_or_insert(Naming::Refs);
        } else {
            return Some(Naming::Closing);
        }
    }
    found
}

/// Whether the description lists the work that remains: a `Remaining:` line with something after the colon.
fn has_remaining(body: &str) -> bool {
    body.lines().any(|line| {
        let line = line.trim();
        line.get(..10)
            .is_some_and(|head| head.eq_ignore_ascii_case("remaining:"))
            && !line[10..].trim().is_empty()
    })
}

/// `body` without its HTML comments and fenced code blocks, which hold examples rather than statements.
pub(super) fn prose(body: &str) -> String {
    let mut uncommented = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(start) = rest.find("<!--") {
        uncommented.push_str(&rest[..start]);
        rest = rest[start + 4..]
            .find("-->")
            .map_or("", |end| &rest[start + 4 + end + 3..]);
    }
    uncommented.push_str(rest);

    let mut fenced = false;
    uncommented
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                fenced = !fenced;
                return false;
            }
            !fenced
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The [`SHIPPED_QUERY`] node of every open issue of `owner/name`, one page at a time.
pub(super) fn reference_pages(
    root: &Path,
    program: &str,
    owner: &str,
    name: &str,
) -> Result<Vec<Value>, String> {
    let mut nodes = Vec::new();
    let mut after: Option<String> = None;
    for _ in 0..super::MAX_PAGES {
        let text = super::graphql(
            root,
            program,
            SHIPPED_QUERY,
            (owner, name),
            after.as_deref(),
        )
        .map_err(|e| format!("gh api graphql (references): {e}"))?;
        let value: Value =
            serde_json::from_str(&text).map_err(|e| format!("references: not JSON: {e}"))?;
        let page = value
            .pointer("/data/repository/issues")
            .ok_or("references: expected a GraphQL payload with data.repository.issues")?;
        nodes.extend(
            page.get("nodes")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .cloned(),
        );
        let next = page
            .pointer("/pageInfo/hasNextPage")
            .and_then(Value::as_bool)
            .filter(|more| *more)
            .and_then(|_| page.pointer("/pageInfo/endCursor").and_then(Value::as_str));
        match next {
            Some(cursor) => after = Some(cursor.to_owned()),
            None => return Ok(nodes),
        }
    }
    Err(format!(
        "gh api graphql: more than {} pages of references, so the read was stopped rather than left to run on",
        super::MAX_PAGES
    ))
}
