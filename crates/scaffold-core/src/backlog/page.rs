//! The backlog page: which section an issue sits in, and the Markdown that lists it.

use serde_json::{Map, Value, json};

use super::{
    BacklogError, Gate, HUMAN_LABEL, Issue, PRIORITIES, TEMPLATE, shipped, shipped_reason, sorted,
};
use crate::template;

/// The name the template engine reports when the template fails to render.
const NAME: &str = "backlog";

/// The section of the page an open issue sits in. The first that applies wins, so an issue is listed once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Missing,
    Human,
    Blocked,
    Progress,
    /// Looks finished: a merged `Refs` pull request, every acceptance box ticked, or every sub-issue closed. Only an issue
    /// nothing else claims lands here, so one with an open pull request or a live branch is in progress instead.
    Shipped,
    /// Not ready under a readiness [`Gate`]: the review has not passed it and no person has set it.
    Review,
    /// Ranked under its priority.
    Ranked,
}

pub fn section(issue: &Issue, gate: &Gate) -> Section {
    if issue.is_missing_a_field() {
        Section::Missing
    } else if issue.needs_human {
        Section::Human
    } else if !issue.blocked_by.is_empty() {
        Section::Blocked
    } else if !issue.pull_requests.is_empty() || !issue.branches.is_empty() {
        Section::Progress
    } else if !shipped(issue).is_empty() {
        Section::Shipped
    } else if !gate.admits(issue) {
        Section::Review
    } else {
        Section::Ranked
    }
}

/// The page for the open issues in `issues`, ranking only what `gate` admits: closed issues, issues of type [`DASHBOARD_TYPE`], the page's own issue and
/// Renovate's Dependency Dashboard are left out.
///
/// # Errors
/// Returns an error when the backlog template fails to render.
pub fn render_page(issues: &[Issue], gate: &Gate) -> Result<String, BacklogError> {
    let open: Vec<Issue> = issues
        .iter()
        .filter(|issue| issue.is_open() && !issue.is_non_work())
        .cloned()
        .collect();
    let sorted = sorted(open);
    let rows = |wanted: Section| -> Vec<Value> {
        sorted
            .iter()
            .filter(|issue| section(issue, gate) == wanted)
            .map(row)
            .collect()
    };

    let mut groups = Vec::new();
    for priority in PRIORITIES {
        let ranked: Vec<Value> = sorted
            .iter()
            .filter(|issue| {
                section(issue, gate) == Section::Ranked
                    && issue.priority.as_deref() == Some(priority)
            })
            .map(row)
            .collect();
        if ranked.is_empty() {
            continue;
        }
        groups.push(json!({ "title": priority, "count": ranked.len(), "rows": ranked }));
    }

    let mut context = Map::new();
    context.insert("total".to_owned(), json!(sorted.len()));
    context.insert("human_label".to_owned(), json!(HUMAN_LABEL));
    context.insert("missing".to_owned(), Value::Array(rows(Section::Missing)));
    context.insert("human".to_owned(), Value::Array(rows(Section::Human)));
    context.insert("groups".to_owned(), Value::Array(groups));
    context.insert("blocked".to_owned(), Value::Array(rows(Section::Blocked)));
    context.insert("progress".to_owned(), Value::Array(rows(Section::Progress)));
    context.insert("shipped".to_owned(), Value::Array(rows(Section::Shipped)));
    let rule = gate.rule();
    context.insert("gated".to_owned(), json!(rule.is_some()));
    context.insert("rule".to_owned(), json!(rule.unwrap_or_default()));
    context.insert("review".to_owned(), Value::Array(rows(Section::Review)));

    let mut page = template::render(NAME, TEMPLATE, &context)
        .map_err(|e| BacklogError::Template(Box::new(e)))?;
    while page.ends_with("\n\n") {
        page.pop();
    }
    if !page.ends_with('\n') {
        page.push('\n');
    }
    Ok(page)
}

/// One table row, already safe for a Markdown cell.
fn row(issue: &Issue) -> Value {
    let or_dash = |value: Option<&str>| value.unwrap_or("—").to_owned();
    let numbers = |numbers: &[u64]| {
        numbers
            .iter()
            .map(|n| format!("#{n}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    json!({
        "number": issue.number,
        "link": if issue.url.is_empty() {
            format!("#{}", issue.number)
        } else {
            format!("[#{}]({})", issue.number, issue.url)
        },
        "opened": issue.opened,
        "type": pill("type", issue.kind.as_deref()),
        "title": one_line(&issue.title),
        "priority": or_dash(issue.priority.as_deref()),
        "effort": pill("effort", issue.effort.as_deref()),
        "blockers": numbers(&issue.blocked_by),
        "pulls": started(issue),
        "why": shipped_reason(issue),
    })
}

/// The cell that says why an issue is in progress: its open pull requests, then its branches.
fn started(issue: &Issue) -> String {
    issue
        .pull_requests
        .iter()
        .map(|n| format!("#{n}"))
        .chain(issue.branches.iter().map(|b| format!("`{b}`")))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Where the pill images are served from: `docs/assets/pills/` on the default branch of this repository, so a consumer's
/// published page loads them from here rather than from its own tree.
pub(super) const PILL_BASE: &str =
    "https://raw.githubusercontent.com/pantheon-org/pantheon-scaffold/main/docs/assets/pills";

/// The values that have a pill image, per axis. A value outside the list is shown as plain text.
pub(super) const PILLS: [(&str, &[&str]); 2] = [
    (
        "type",
        &[
            "Bug",
            "Feature",
            "Task",
            "Spike",
            "Documentation",
            "Question",
            "Dashboard",
        ],
    ),
    ("effort", &["Low", "Medium", "High"]),
];

/// The file name, without its directory, of the pill image for `value` on `axis`, when there is one.
pub(super) fn pill_file(axis: &str, value: &str) -> Option<String> {
    let (_, known) = PILLS.iter().find(|(name, _)| *name == axis)?;
    known
        .contains(&value)
        .then(|| format!("{axis}-{}.svg", value.to_lowercase()))
}

/// A table cell for `value` on `axis`: the pill image, with the value as its alt text, or `—` when it is unset, or the
/// plain value when it has no pill (a value the field no longer offers is kept and reported, never hidden).
pub(super) fn pill(axis: &str, value: Option<&str>) -> String {
    let Some(value) = value else {
        return "—".to_owned();
    };
    match pill_file(axis, value) {
        Some(file) => format!("![{value}]({PILL_BASE}/{file})"),
        None => value.to_owned(),
    }
}

/// A value that sits in one Markdown table cell: no newline, no run of spaces, and no unescaped pipe.
fn one_line(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('|', "\\|")
}
