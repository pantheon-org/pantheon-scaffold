//! The backlog order. The issue type and the `Priority` and `Effort` issue fields on the open issues
//! are the source of truth, and `render` prints the order from the tracker when it is asked for, so
//! there is no stored page that can disagree with the issues it lists.
//!
//! `check` fails when an open issue has no type, no priority or no effort, which is the state of an issue
//! nobody has read yet, and when it still carries a label the type or the fields replaced. It also fails
//! when an issue was closed as not planned and names neither a `docs/not-doing.yaml` entry nor the issue
//! that supersedes it, because an outcome recorded nowhere is indistinguishable from work that was done. And it fails when
//! an open `Bug`, `Feature` or `Task` has no `## Consumer impact` section, because a change that reaches consumer
//! repositories must say how it is enforced, warned about and migrated (`.agents/rules/consumer-impact.md`).
//! The order is computed from the fields — priority, then effort, then age — and stored nowhere, so it
//! cannot go stale. Nothing here reads the clock.
//!
//! `gh issue list` cannot read an issue field, so the tracker is read over GraphQL: one query per page of
//! issues, following `pageInfo.endCursor` until it runs out.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use scaffold_core::template;
use serde_json::{Map, Value, json};

use crate::not_doing;

const TEMPLATE: &str = include_str!("../assets/backlog.md.j2");
/// The name the template engine reports when the template fails to render.
const NAME: &str = "backlog";
const USAGE: &str = "usage: scaffold-release backlog <render | check> [--issues <file>]";
/// The line an issue closed as not planned carries, naming the record that explains the refusal.
const MARKER: &str = "Not-doing:";
/// The line an issue closed as not planned carries when it is a redirect rather than a refusal: the issue that does the work.
/// A duplicate is not a decision not to do something, so it does not belong in the not-doing record.
const SUPERSEDED: &str = "Superseded-by:";

/// One page of issues, with the type and both axes. `$after` is the cursor of the next page.
const QUERY: &str = r#"query($owner: String!, $name: String!, $after: String) {
  repository(owner: $owner, name: $name) {
    issues(first: 100, after: $after, states: [OPEN, CLOSED], orderBy: {field: CREATED_AT, direction: ASC}) {
      pageInfo { hasNextPage endCursor }
      nodes {
        number title url createdAt state stateReason body
        issueType { name }
        labels(first: 30) { nodes { name } }
        issueFieldValues(first: 20) { nodes {
          __typename
          ... on IssueFieldSingleSelectValue {
            field { ... on IssueFieldSingleSelect { name } }
            value
          }
        } }
      }
    }
  }
}"#;

/// The priority values, highest first: the options of the `Priority` issue field.
pub const PRIORITIES: [&str; 4] = ["Urgent", "High", "Medium", "Low"];
/// The effort values, smallest first so the cheapest work comes first: the options of the `Effort` issue field.
pub const EFFORTS: [&str; 3] = ["Low", "Medium", "High"];
/// The issue types the forms set. The first three exist in every account, the last three are this account's.
pub const TYPES: [&str; 6] = [
    "Bug",
    "Feature",
    "Task",
    "Spike",
    "Documentation",
    "Question",
];
/// The heading every open issue of [`IMPACT_TYPES`] carries, answering whether the change reaches consumer repositories.
pub const IMPACT: &str = "Consumer impact";
/// The types that describe a change, and so must say whether it reaches consumers. A spike, a question or a documentation
/// fix produces evidence or prose, not a change to what renders.
pub const IMPACT_TYPES: [&str; 3] = ["Bug", "Feature", "Task"];
/// The labels the type and the fields replaced. One of these still on an issue is a second copy of a fact.
pub const RETIRED: [&str; 10] = [
    "bug",
    "enhancement",
    "documentation",
    "question",
    "priority: now",
    "priority: next",
    "priority: later",
    "effort: small",
    "effort: half-day",
    "effort: days",
];

/// One issue, as far as the page and the checks need it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub number: u64,
    pub title: String,
    pub url: String,
    /// The date part of `createdAt`, which is what orders two issues of the same priority and effort.
    pub opened: String,
    /// The native issue type: `Bug`, `Feature`, `Task`, `Spike`, `Documentation` or `Question`.
    pub kind: Option<String>,
    /// The value of the `Priority` field.
    pub priority: Option<String>,
    /// The value of the `Effort` field.
    pub effort: Option<String>,
    /// Labels the type and the fields replaced, still on the issue, so a stale label is reported instead of ignored.
    pub retired: Vec<String>,
    /// A `Priority` or `Effort` value the field no longer offers, so a renamed option is reported rather than silently unranked.
    pub unknown: Vec<String>,
    /// `OPEN` or `CLOSED`.
    pub state: String,
    /// Why a closed issue was closed: `COMPLETED` or `NOT_PLANNED`.
    pub state_reason: Option<String>,
    /// The not-doing entry a `NOT_PLANNED` close names, when it names one.
    pub not_doing: Option<String>,
    /// The issue a `NOT_PLANNED` close redirects to, when the close is a duplicate or a supersession rather than a refusal.
    pub successor: Option<String>,
    /// Whether the body has a `## Consumer impact` section with an answer in it (`.agents/rules/consumer-impact.md`).
    pub impact: bool,
}

impl Issue {
    fn is_open(&self) -> bool {
        self.state == "OPEN"
    }

    /// A refusal with nothing recorded is the state this check exists to make visible.
    fn is_refusal(&self) -> bool {
        !self.is_open() && self.state_reason.as_deref() == Some("NOT_PLANNED")
    }
}

/// `render` prints the order, `check` reports what is unrated.
pub fn command(args: &[&str], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let (action, options) = match parse_args(args) {
        Ok(parsed) => parsed,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            return 2;
        }
    };
    let issues = match load(root, options.issues.as_deref()) {
        Ok(issues) => issues,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            return 1;
        }
    };
    match action {
        "render" => {
            let open: Vec<Issue> = issues
                .iter()
                .filter(|issue| issue.is_open())
                .cloned()
                .collect();
            match render_page(&open) {
                Ok(page) => {
                    let _ = write!(out, "{page}");
                    0
                }
                Err(message) => {
                    let _ = writeln!(err, "{message}");
                    1
                }
            }
        }
        _ => {
            let entries = if issues.iter().any(Issue::is_refusal) {
                match not_doing::ids(root) {
                    Ok(entries) => entries,
                    Err(message) => {
                        let _ = writeln!(err, "{message}");
                        return 1;
                    }
                }
            } else {
                BTreeSet::new()
            };
            let problems = problems(&issues, &entries);
            if problems.is_empty() {
                let open = issues.iter().filter(|issue| issue.is_open()).count();
                let _ = writeln!(
                    out,
                    "every open issue carries a type, a priority and an effort ({open} {}), and every not-planned close is recorded",
                    plural(open)
                );
                return 0;
            }
            for problem in &problems {
                let _ = writeln!(err, "{problem}");
            }
            let _ = writeln!(
                err,
                "{} problem(s); rate each one, then run `cargo run -p scaffold-release -- backlog render` to see the order",
                problems.len()
            );
            1
        }
    }
}

#[derive(Debug)]
struct Options {
    issues: Option<String>,
}

/// Splits `<render | check>` from its flags. The first argument is the action, so a missing one is usage.
fn parse_args(args: &[&str]) -> Result<(&'static str, Options), String> {
    let (action, rest) = match args.split_first() {
        Some((&"render", rest)) => ("render", rest),
        Some((&"check", rest)) => ("check", rest),
        _ => return Err(USAGE.to_owned()),
    };
    let mut options = Options { issues: None };
    let mut rest = rest.iter();
    while let Some(argument) = rest.next() {
        match *argument {
            "--issues" => match rest.next() {
                Some(file) => options.issues = Some((*file).to_owned()),
                None => return Err(format!("--issues needs a file\n{USAGE}")),
            },
            other => return Err(format!("unknown argument {other:?}\n{USAGE}")),
        }
    }
    Ok((action, options))
}

/// Reads the issues from `gh`, or from a saved payload given with `--issues`.
fn load(root: &Path, source: Option<&str>) -> Result<Vec<Issue>, String> {
    match source {
        Some(file) => {
            let path = if Path::new(file).is_absolute() {
                Path::new(file).to_path_buf()
            } else {
                root.join(file)
            };
            let text =
                std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            parse_issues(&text).map_err(|e| format!("{}: {e}", path.display()))
        }
        None => from_gh(root, "gh"),
    }
}

/// Runs one command and returns its stdout, or its stderr as the error.
fn run(program: &str, root: &Path, args: &[&str]) -> Result<String, String> {
    let output = std::process::Command::new(program)
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Reads every issue with `gh`: the repository's name, then one GraphQL page at a time. The program is a
/// parameter so a test can point the same code at a script that fails, which is the only way to reach the
/// refusal without breaking the real `gh` for every other test.
fn from_gh(root: &Path, program: &str) -> Result<Vec<Issue>, String> {
    let repo = run(
        program,
        root,
        &[
            "repo",
            "view",
            "--json",
            "nameWithOwner",
            "--jq",
            ".nameWithOwner",
        ],
    )
    .map_err(|e| format!("gh repo view: {e}"))?;
    let (owner, name) = repo
        .trim()
        .split_once('/')
        .ok_or_else(|| format!("gh repo view: expected owner/name, got {repo:?}"))?;

    let mut issues = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let mut args = vec![
            "api".to_owned(),
            "graphql".to_owned(),
            "-f".to_owned(),
            format!("query={QUERY}"),
            "-f".to_owned(),
            format!("owner={owner}"),
            "-f".to_owned(),
            format!("name={name}"),
        ];
        if let Some(cursor) = &after {
            args.push("-f".to_owned());
            args.push(format!("after={cursor}"));
        }
        let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
        let text = run(program, root, &borrowed).map_err(|e| {
            format!("gh api graphql: {e}\nInstall the GitHub CLI, or save the query's JSON and pass --issues <file>")
        })?;
        let (page, next) = parse_page(&text)?;
        issues.extend(page);
        match next {
            Some(cursor) => after = Some(cursor),
            None => break,
        }
    }
    Ok(issues)
}

/// One GraphQL page: its issues and, when there is one, the cursor of the next page.
fn parse_page(text: &str) -> Result<(Vec<Issue>, Option<String>), String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
    let page = value
        .pointer("/data/repository/issues")
        .or_else(|| value.pointer("/repository/issues"))
        .ok_or("expected a GraphQL payload with data.repository.issues")?;
    let nodes = page
        .get("nodes")
        .ok_or("the GraphQL page has no nodes array")?;
    let issues = parse_nodes(nodes)?;
    let has_next = page
        .pointer("/pageInfo/hasNextPage")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let next = if has_next {
        page.pointer("/pageInfo/endCursor")
            .and_then(Value::as_str)
            .map(str::to_owned)
    } else {
        None
    };
    Ok((issues, next))
}

/// Turns a saved payload into issues. It takes either the whole GraphQL response or the `nodes` array, so
/// `--issues` reads what a person saved from `gh api graphql` without editing it.
fn parse_issues(text: &str) -> Result<Vec<Issue>, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
    if let Some(nodes) = value.as_array() {
        return parse_nodes(&Value::Array(nodes.clone()));
    }
    parse_page(text).map(|(issues, _)| issues)
}

/// One issue per node, reading the type and the two fields by name.
fn parse_nodes(nodes: &Value) -> Result<Vec<Issue>, String> {
    let array = nodes
        .as_array()
        .ok_or("expected a JSON array of issues, as `gh api graphql` prints")?;
    let mut issues = Vec::new();
    for entry in array {
        let number = entry
            .get("number")
            .and_then(Value::as_u64)
            .ok_or("an entry has no integer `number`")?;
        let mut issue = Issue {
            number,
            title: entry
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            url: entry
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            opened: entry
                .get("createdAt")
                .and_then(Value::as_str)
                .map(|created| created.chars().take(10).collect())
                .unwrap_or_default(),
            kind: entry
                .pointer("/issueType/name")
                .and_then(Value::as_str)
                .map(str::to_owned),
            priority: None,
            effort: None,
            retired: Vec::new(),
            unknown: Vec::new(),
            state: entry
                .get("state")
                .and_then(Value::as_str)
                .unwrap_or("OPEN")
                .to_owned(),
            state_reason: entry
                .get("stateReason")
                .and_then(Value::as_str)
                .map(str::to_owned),
            not_doing: entry
                .get("body")
                .and_then(Value::as_str)
                .and_then(|body| marker(body, MARKER)),
            successor: entry
                .get("body")
                .and_then(Value::as_str)
                .and_then(|body| marker(body, SUPERSEDED)),
            impact: entry
                .get("body")
                .and_then(Value::as_str)
                .is_some_and(has_impact),
        };
        for label in entry
            .pointer("/labels/nodes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(name) = label.get("name").and_then(Value::as_str) else {
                continue;
            };
            if RETIRED.contains(&name) {
                issue.retired.push(name.to_owned());
            }
        }
        for field in entry
            .pointer("/issueFieldValues/nodes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let name = field
                .pointer("/field/name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let value = match field.get("value").and_then(Value::as_str) {
                Some(value) if !value.is_empty() => value,
                _ => continue,
            };
            match name {
                "Priority" => {
                    if !PRIORITIES.contains(&value) {
                        issue.unknown.push(format!(
                            "Priority {value:?} is not a value the field offers"
                        ));
                    }
                    issue.priority = Some(value.to_owned());
                }
                "Effort" => {
                    if !EFFORTS.contains(&value) {
                        issue
                            .unknown
                            .push(format!("Effort {value:?} is not a value the field offers"));
                    }
                    issue.effort = Some(value.to_owned());
                }
                _ => {}
            }
        }
        issues.push(issue);
    }
    Ok(issues)
}

/// The value a line beginning with `marker` gives, with backticks and surrounding whitespace stripped, so the marker may be
/// written as prose or as code.
fn marker(body: &str, marker: &str) -> Option<String> {
    body.lines()
        .find_map(|line| line.trim().strip_prefix(marker))
        .map(|rest| rest.trim().trim_matches('`').trim().to_owned())
        .filter(|value| !value.is_empty())
}

/// Whether `body` has a `Consumer impact` heading (level 2 or deeper) followed, before the next heading, by a line that
/// says something. A horizontal rule or a `_Generated by ..._` footer is not an answer; `None: <reason>` is.
fn has_impact(body: &str) -> bool {
    let mut lines = body.lines().map(str::trim);
    let found = lines.by_ref().any(|line| {
        line.starts_with("##")
            && line
                .trim_start_matches('#')
                .trim()
                .eq_ignore_ascii_case(IMPACT)
    });
    found
        && lines.take_while(|line| !line.starts_with('#')).any(|line| {
            !line.is_empty()
                && !line.chars().all(|c| c == '-')
                && !line.starts_with("_Generated by")
        })
}

/// One message per issue that cannot be accounted for, naming the type, the field, the entry or the successor it is missing.
fn problems(issues: &[Issue], entries: &BTreeSet<String>) -> Vec<String> {
    let mut problems = Vec::new();
    for issue in issues {
        if issue.is_refusal() {
            match issue.not_doing.as_deref() {
                Some(id) if !entries.contains(id) => problems.push(format!(
                    "#{}: `{MARKER} {id}` names no entry in {}",
                    issue.number,
                    not_doing::SOURCE
                )),
                Some(_) => {}
                None if issue.successor.is_some() => {}
                None => problems.push(format!(
                    "#{}: closed as not planned but names neither `{MARKER} <id>` nor `{SUPERSEDED} #<issue>`, so the outcome is recorded nowhere ({})",
                    issue.number,
                    not_doing::SOURCE
                )),
            }
            continue;
        }
        if !issue.is_open() {
            continue;
        }
        if issue.kind.is_none() {
            problems.push(format!(
                "#{}: no issue type, so what kind of work it is is unknown ({})",
                issue.number,
                TYPES.join(", ")
            ));
        }
        if issue.priority.is_none() {
            problems.push(format!(
                "#{}: no Priority field, so it cannot be ranked ({})",
                issue.number,
                PRIORITIES.join(", ")
            ));
        }
        if issue.effort.is_none() {
            problems.push(format!(
                "#{}: no Effort field, so its cost is unknown ({})",
                issue.number,
                EFFORTS.join(", ")
            ));
        }
        if !issue.impact
            && issue
                .kind
                .as_deref()
                .is_some_and(|kind| IMPACT_TYPES.contains(&kind))
        {
            problems.push(format!(
                "#{}: no `## {IMPACT}` section, so whether it reaches consumer repositories is unanswered (write `None: <reason>` when it does not; .agents/rules/consumer-impact.md)",
                issue.number
            ));
        }
        for label in &issue.retired {
            problems.push(format!(
                "#{}: label {label:?} is retired; its type or field carries that fact now",
                issue.number
            ));
        }
        for value in &issue.unknown {
            problems.push(format!("#{}: {value}", issue.number));
        }
    }
    problems
}

/// The order, as Markdown.
fn render_page(issues: &[Issue]) -> Result<String, String> {
    let sorted = sorted(issues.to_vec());
    let incomplete = sorted
        .iter()
        .filter(|issue| issue.priority.is_none() || issue.effort.is_none())
        .count();

    let mut groups = Vec::new();
    for priority in PRIORITIES {
        let ranked: Vec<&Issue> = sorted
            .iter()
            .filter(|issue| issue.priority.as_deref() == Some(priority))
            .collect();
        if ranked.is_empty() {
            continue;
        }
        groups.push(json!({
            "title": priority,
            "count": ranked.len(),
            "rows": ranked.iter().map(|issue| row(issue)).collect::<Vec<_>>(),
        }));
    }
    let unranked: Vec<Value> = sorted
        .iter()
        .filter(|issue| issue.priority.is_none())
        .map(row)
        .collect();

    let mut context = Map::new();
    context.insert("total".to_owned(), json!(sorted.len()));
    context.insert("incomplete".to_owned(), json!(incomplete));
    context.insert("groups".to_owned(), Value::Array(groups));
    context.insert("unranked".to_owned(), Value::Array(unranked));

    let mut page = template::render(NAME, TEMPLATE, &context).map_err(|e| e.to_string())?;
    while page.ends_with("\n\n") {
        page.pop();
    }
    if !page.ends_with('\n') {
        page.push('\n');
    }
    Ok(page)
}

/// Priority, then effort, then the oldest first, then the number so two issues of one day never swap.
fn sorted(mut issues: Vec<Issue>) -> Vec<Issue> {
    issues.sort_by(|a, b| {
        rank(&PRIORITIES, a.priority.as_deref())
            .cmp(&rank(&PRIORITIES, b.priority.as_deref()))
            .then_with(|| {
                rank(&EFFORTS, a.effort.as_deref()).cmp(&rank(&EFFORTS, b.effort.as_deref()))
            })
            .then_with(|| a.opened.cmp(&b.opened))
            .then_with(|| a.number.cmp(&b.number))
    });
    issues
}

/// Where a value sits in its axis. A missing or unknown value sorts after every known one.
fn rank(axis: &[&str], value: Option<&str>) -> usize {
    value
        .and_then(|value| axis.iter().position(|known| *known == value))
        .unwrap_or(axis.len())
}

/// One table row, already safe for a Markdown cell.
fn row(issue: &Issue) -> Value {
    json!({
        "number": issue.number,
        "link": if issue.url.is_empty() {
            format!("#{}", issue.number)
        } else {
            format!("[#{}]({})", issue.number, issue.url)
        },
        "opened": issue.opened,
        "type": match issue.kind.as_deref() {
            Some(kind) => kind.to_owned(),
            None => "—".to_owned(),
        },
        "title": one_line(&issue.title),
        "effort": match issue.effort.as_deref() {
            Some(effort) => effort.to_owned(),
            None => "—".to_owned(),
        },
    })
}

/// A value that sits in one Markdown table cell: no newline, no run of spaces, and no unescaped pipe.
fn one_line(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('|', "\\|")
}

fn plural(count: usize) -> &'static str {
    if count == 1 { "issue" } else { "issues" }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn issue(number: u64, priority: Option<&str>, effort: Option<&str>, opened: &str) -> Issue {
        Issue {
            number,
            title: format!("issue {number}"),
            url: format!("https://example.com/{number}"),
            opened: opened.to_owned(),
            kind: Some("Task".to_owned()),
            priority: priority.map(str::to_owned),
            effort: effort.map(str::to_owned),
            retired: Vec::new(),
            unknown: Vec::new(),
            state: "OPEN".to_owned(),
            state_reason: None,
            not_doing: None,
            successor: None,
            impact: true,
        }
    }

    fn lines(page: &str) -> Vec<&str> {
        page.lines()
            .filter(|line| line.starts_with("| [#"))
            .collect()
    }

    #[test]
    fn orders_by_priority_then_effort_then_age() {
        let sorted = sorted(vec![
            issue(1, Some("Low"), Some("Low"), "2026-01-01"),
            issue(2, Some("Urgent"), Some("High"), "2026-01-01"),
            issue(3, Some("Urgent"), Some("Low"), "2026-02-01"),
            issue(4, Some("Urgent"), Some("Low"), "2026-01-01"),
        ]);
        let numbers: Vec<u64> = sorted.iter().map(|issue| issue.number).collect();
        assert_eq!(numbers, [4, 3, 2, 1]);
    }

    #[test]
    fn an_issue_with_no_priority_is_unranked_and_counted() {
        let page = render_page(&[issue(7, None, Some("Low"), "2026-01-01")]).unwrap();
        assert!(page.contains("## No priority (1)"), "{page}");
        assert!(page.contains("1 open, 1 missing a field"), "{page}");
        assert!(page.contains("[#7]"), "{page}");
    }

    #[test]
    fn a_missing_effort_is_a_dash_and_still_counts_as_incomplete() {
        let page = render_page(&[issue(8, Some("Urgent"), None, "2026-01-01")]).unwrap();
        assert!(
            page.contains("| [#8](https://example.com/8) | Task | — |"),
            "{page}"
        );
        assert!(page.contains("1 missing a field"), "{page}");
        assert!(!page.contains("## No priority"), "{page}");
    }

    #[test]
    fn a_title_is_one_table_cell() {
        let mut with_pipe = issue(9, Some("Urgent"), Some("Low"), "2026-01-01");
        with_pipe.title = "a | b\nc".to_owned();
        let page = render_page(&[with_pipe]).unwrap();
        assert!(page.contains("| a \\| b c |"), "{page}");
    }

    #[test]
    fn the_page_is_the_same_every_render() {
        let issues = vec![
            issue(2, Some("High"), Some("High"), "2026-02-01"),
            issue(1, Some("Urgent"), None, "2026-01-01"),
        ];
        let first = render_page(&issues).unwrap();
        let second = render_page(&issues).unwrap();
        assert_eq!(first, second);
        assert!(first.ends_with("|\n"), "{first:?}");
    }

    #[test]
    fn the_groups_are_the_ones_with_issues() {
        let issues = vec![
            issue(1, Some("Urgent"), Some("Low"), "2026-01-01"),
            issue(2, Some("Low"), Some("High"), "2026-01-01"),
        ];
        let page = render_page(&issues).unwrap();
        let headings: Vec<&str> = page
            .lines()
            .filter(|line| line.starts_with("## "))
            .collect();
        assert_eq!(headings, ["## Urgent (1)", "## Low (1)"]);
        assert_eq!(lines(&page).len(), 2);
    }

    #[test]
    fn check_names_the_field_and_the_type_an_issue_is_missing() {
        let mut untyped = issue(4, None, Some("Low"), "2026-01-01");
        untyped.kind = None;
        let problems = problems(
            &[untyped, issue(5, Some("Urgent"), None, "2026-01-01")],
            &BTreeSet::new(),
        );
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert!(problems[0].starts_with("#4: no issue type"), "{problems:?}");
        assert!(
            problems[1].starts_with("#4: no Priority field"),
            "{problems:?}"
        );
        assert!(
            problems[2].starts_with("#5: no Effort field"),
            "{problems:?}"
        );
    }

    #[test]
    fn an_open_feature_bug_or_task_with_no_consumer_impact_section_is_reported() {
        let mut feature = issue(10, Some("Low"), Some("Low"), "2026-01-01");
        feature.kind = Some("Feature".to_owned());
        feature.impact = false;
        let mut spike = issue(11, Some("Low"), Some("Low"), "2026-01-01");
        spike.kind = Some("Spike".to_owned());
        spike.impact = false;
        let problems = problems(&[feature, spike], &BTreeSet::new());
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with("#10: no `## Consumer impact` section"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_consumer_impact_section_needs_an_answer_and_none_is_one() {
        assert!(has_impact(
            "## Gap\n\nx\n\n## Consumer impact\n\nNone: this repository only.\n"
        ));
        assert!(has_impact(
            "### consumer impact\n- **Enforce:** check fails.\n"
        ));
        assert!(!has_impact("## Gap\n\nx\n"));
        assert!(!has_impact("## Consumer impact\n\n## Evidence\n\ny\n"));
        assert!(!has_impact(
            "## Consumer impact\n\n---\n_Generated by a tool_\n"
        ));
        assert!(!has_impact("We should think about consumer impact."));
    }

    #[test]
    fn the_section_is_read_from_the_body() {
        let payload = r###"{"data":{"repository":{"issues":{"nodes":[{"number":12,"title":"t","url":"u","createdAt":"2026-12-14T01:00:00Z","state":"OPEN","issueType":{"name":"Bug"},"body":"## Consumer impact\n\nNone: docs only.","labels":{"nodes":[]},"issueFieldValues":{"nodes":[]}},{"number":13,"title":"t","url":"u","createdAt":"2026-12-14T01:00:00Z","state":"OPEN","issueType":{"name":"Bug"},"labels":{"nodes":[]},"issueFieldValues":{"nodes":[]}}]}}}}"###;
        let issues = parse_issues(payload).unwrap();
        assert!(issues[0].impact);
        assert!(!issues[1].impact);
    }

    #[test]
    fn a_retired_label_is_reported_not_ignored() {
        let payload = r#"{"data":{"repository":{"issues":{"nodes":[{"number":6,"title":"t","url":"u","createdAt":"2026-12-14T01:00:00Z","state":"OPEN","issueType":{"name":"Feature"},"labels":{"nodes":[{"name":"enhancement"},{"name":"priority: now"}]},"issueFieldValues":{"nodes":[]}}]}}}}"#;
        let issues = parse_issues(payload).unwrap();
        assert_eq!(issues[0].retired, ["enhancement", "priority: now"]);
        assert_eq!(issues[0].priority, None);
        assert_eq!(problems(&issues, &BTreeSet::new()).len(), 5); // no Priority, no Effort, two retired labels, no Consumer impact section
    }

    #[test]
    fn the_type_and_both_fields_are_read_by_name() {
        let payload = r#"{"data":{"repository":{"issues":{"nodes":[{"number":319,"title":"feat(triage): rate issues","url":"https://github.com/o/r/issues/319","createdAt":"2026-12-14T09:12:00Z","state":"OPEN","issueType":{"name":"Task"},"labels":{"nodes":[]},"issueFieldValues":{"nodes":[{"__typename":"IssueFieldSingleSelectValue","field":{"name":"Priority"},"value":"Urgent"},{"__typename":"IssueFieldSingleSelectValue","field":{"name":"Effort"},"value":"Medium"}]}}]}}}}"#;
        let issues = parse_issues(payload).unwrap();
        assert_eq!(
            issues,
            [Issue {
                number: 319,
                title: "feat(triage): rate issues".to_owned(),
                url: "https://github.com/o/r/issues/319".to_owned(),
                opened: "2026-12-14".to_owned(),
                kind: Some("Task".to_owned()),
                priority: Some("Urgent".to_owned()),
                effort: Some("Medium".to_owned()),
                retired: Vec::new(),
                unknown: Vec::new(),
                state: "OPEN".to_owned(),
                state_reason: None,
                not_doing: None,
                successor: None,
                impact: false,
            }]
        );
    }

    #[test]
    fn a_value_the_field_no_longer_offers_is_reported() {
        let payload = r#"{"data":{"repository":{"issues":{"nodes":[{"number":7,"title":"t","url":"u","createdAt":"2026-12-14T01:00:00Z","state":"OPEN","issueType":{"name":"Bug"},"labels":{"nodes":[]},"issueFieldValues":{"nodes":[{"field":{"name":"Priority"},"value":"Blocker"}]}}]}}}}"#;
        let issues = parse_issues(payload).unwrap();
        assert_eq!(issues[0].priority.as_deref(), Some("Blocker"));
        let problems = problems(&issues, &BTreeSet::new());
        assert!(
            problems.iter().any(|p| p.contains("Priority \"Blocker\"")),
            "{problems:?}"
        );
    }

    #[test]
    fn an_empty_field_value_is_read_as_unset() {
        let payload = r#"{"data":{"repository":{"issues":{"nodes":[{"number":8,"title":"t","url":"u","createdAt":"2026-12-14T01:00:00Z","state":"OPEN","issueType":{"name":"Bug"},"labels":{"nodes":[]},"issueFieldValues":{"nodes":[{"field":{"name":"Priority"},"value":""},{"field":{"name":"Effort"},"value":"Low"}]}}]}}}}"#;
        let issues = parse_issues(payload).unwrap();
        assert_eq!(issues[0].priority, None);
        assert_eq!(issues[0].effort.as_deref(), Some("Low"));
        let problems = problems(&issues, &BTreeSet::new());
        assert!(
            problems
                .iter()
                .any(|p| p.starts_with("#8: no Priority field")),
            "{problems:?}"
        );
    }

    #[test]
    fn a_page_names_the_cursor_of_the_next_one() {
        let payload = r#"{"data":{"repository":{"issues":{"pageInfo":{"hasNextPage":true,"endCursor":"CUR"},"nodes":[{"number":1,"title":"t","url":"u","createdAt":"2026-12-14T01:00:00Z","state":"OPEN"}]}}}}"#;
        let (issues, next) = parse_page(payload).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(next.as_deref(), Some("CUR"));
        let (_, next) = parse_page(&payload.replace("true", "false")).unwrap();
        assert_eq!(next, None);
    }

    #[test]
    fn a_payload_that_is_not_a_list_of_issues_is_refused() {
        assert!(
            parse_issues("{}")
                .unwrap_err()
                .contains("data.repository.issues")
        );
        assert!(parse_issues("not json").unwrap_err().contains("not JSON"));
        assert!(
            parse_issues(r#"[{"title":"no number"}]"#)
                .unwrap_err()
                .contains("number")
        );
    }

    #[test]
    fn plural_names_one_or_several() {
        assert_eq!(plural(0), "issues");
        assert_eq!(plural(1), "issue");
        assert_eq!(plural(2), "issues");
    }

    #[test]
    fn a_gh_that_fails_is_an_error_carrying_its_stderr() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("gh");
        std::fs::write(&program, "#!/bin/sh\necho boom >&2\nexit 1\n").unwrap();
        crate::testutil::settle(&program);
        let error = from_gh(dir.path(), &program.display().to_string()).unwrap_err();
        assert!(error.contains("boom"), "{error}");
        assert!(error.starts_with("gh repo view:"), "{error}");
    }

    #[test]
    fn usage_names_the_actions() {
        assert_eq!(parse_args(&[]).unwrap_err(), USAGE);
        assert!(
            parse_args(&["render", "--issues"])
                .unwrap_err()
                .contains("--issues needs a file")
        );
        assert!(
            parse_args(&["render", "--nope"])
                .unwrap_err()
                .contains("unknown argument")
        );
        let (action, options) = parse_args(&["check", "--issues", "x.json"]).unwrap();
        assert_eq!(action, "check");
        assert_eq!(options.issues.as_deref(), Some("x.json"));
        assert!(
            parse_args(&["render", "--write"]).is_err(),
            "the flag that stored the page is gone, so it is usage"
        );
    }
}
