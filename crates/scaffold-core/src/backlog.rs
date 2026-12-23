//! The backlog order: the open issues ranked by the `Priority` and `Effort` issue fields, then by age, read from the
//! tracker over GraphQL. The issue type and the two fields are the source of truth; this module computes the order and
//! renders it as one Markdown page, and stores nothing.
//!
//! `pantheon-scaffold backlog render` prints the page. `pantheon-scaffold backlog publish` writes it into the body of one
//! issue, found by the marker line the page starts with ([`MARKER`]), creating and pinning that issue the first time, so a
//! repository that opts in (`options.backlogIssue`) can read its order on GitHub without running a command
//! (ADR-0035). This repository's own `scaffold-release backlog` uses the same reading and rendering, and adds the checks.
//!
//! Each open work issue sits in exactly one section of the page: missing a field, then needs a person (the [`HUMAN_LABEL`]
//! label), then blocked (an open issue in its `blockedBy`), then in progress (an open pull request that closes it or says `Refs` for it, or a remote branch named `<type>/<issue>-<slug>` for it), then possibly shipped
//! (see [`shipped`]), and otherwise under its priority. With a readiness field named ([`Gate`]), an issue no earlier section claims is
//! ranked only when that field reads [`READY`], and waits under "Needs review" otherwise (#684, ADR-0060). Issues of type [`DASHBOARD_TYPE`], the published page and Renovate's Dependency Dashboard
//! are not work and are left out.
//! Within a section the order is priority, then effort, then the oldest first. Nothing here reads the clock, so the same
//! tracker renders the same page.
//!
//! `gh issue list` cannot read an issue field, so the tracker is read with `gh api graphql`: one query per page of issues,
//! following `pageInfo.endCursor` until it runs out. The program is a parameter so a test can stand a script in for `gh`.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::template;

pub mod migrate;
mod readiness;
mod shipped;

pub use readiness::{
    BACKLOG, BACKLOG_CATEGORY, CATEGORIES, Gate, GateName, PLANNED, READINESS, READY, STARTED,
    Status,
};
pub use shipped::{SHIPPED_QUERY, Shipped, shipped, shipped_reason};

const TEMPLATE: &str = include_str!("../assets/backlog.md.j2");
/// The name the template engine reports when the template fails to render.
const NAME: &str = "backlog";
/// The first line of the published page, and how `publish` finds the issue that holds it. An HTML comment, so GitHub
/// does not show it.
pub const MARKER: &str = "<!-- pantheon-scaffold:backlog -->";
/// The title `publish` gives the issue it creates. A person may rename it: the marker, not the title, finds it.
pub const TITLE: &str = "Backlog";
/// The native issue type of generated dashboards and tracking pages, which are not work.
pub const DASHBOARD_TYPE: &str = "Dashboard";
/// The issue type that is finished in parts: its sub-issues, not one pull request, say when it is done.
pub const FEATURE: &str = "Feature";
/// The fixed title Renovate gives its pinned Dependency Dashboard issue.
const DASHBOARD_TITLE: &str = "Dependency Dashboard";
/// The opening line of Renovate's Dependency Dashboard body, which with the title identifies it as non-work.
const DASHBOARD_SIGNATURE: &str = "This issue lists Renovate updates and detected dependencies.";
/// The link Renovate's Dependency Dashboard body carries to its documentation.
const DASHBOARD_DOCS: &str = "https://docs.renovatebot.com/key-concepts/dashboard/";
/// The label that moves an issue to "Needs a person": its next step is a decision or an action only a person can take.
pub const HUMAN_LABEL: &str = "needs-human";
/// The most pages of 100 issues one read follows, so a reply whose cursor never runs out cannot keep the read going for ever.
pub const MAX_PAGES: usize = 100;
/// The largest body GitHub accepts for an issue, in characters.
pub const MAX_BODY: usize = 65_536;
/// The line an issue closed as not planned carries, naming the record that explains the refusal.
pub const NOT_DOING: &str = "Not-doing:";
/// The line an issue closed as not planned carries when it is a redirect rather than a refusal: the issue that does the work.
pub const SUPERSEDED: &str = "Superseded-by:";

/// One page of issues, with the type, both axes, what blocks each one and the pull requests that close it. `$after` is
/// the cursor of the next page.
pub const QUERY: &str = r#"query($owner: String!, $name: String!, $after: String) {
  repository(owner: $owner, name: $name) {
    issues(first: 100, after: $after, states: [OPEN, CLOSED], orderBy: {field: CREATED_AT, direction: ASC}) {
      pageInfo { hasNextPage endCursor }
      nodes {
        id number title url createdAt state stateReason body isPinned
        issueType { name }
        status { name category { key } }
        labels(first: 30) { nodes { name } }
        blockedBy(first: 20) { nodes { number state } }
        closedByPullRequestsReferences(first: 10) { nodes { number state url } }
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

/// One page of the repository's branch names. `$after` is the cursor of the next page.
pub const BRANCHES_QUERY: &str = r#"query($owner: String!, $name: String!, $after: String) {
  repository(owner: $owner, name: $name) {
    refs(refPrefix: "refs/heads/", first: 100, after: $after) {
      pageInfo { hasNextPage endCursor }
      nodes { name }
    }
  }
}"#;

/// The commit types a branch `<type>/<issue>-<slug>` may start with. They are `.github/commit-types.txt`, which a test
/// compares them with, and the pattern of `.github/scripts/check-branch-issue.sh`.
pub const BRANCH_TYPES: [&str; 11] = [
    "build", "chore", "ci", "docs", "feat", "fix", "perf", "refactor", "revert", "style", "test",
];

/// Pins the issue `publish` created, so it is the first thing on the issues page.
const PIN: &str = "mutation($id: ID!) { pinIssue(input: {issueId: $id}) { issue { number } } }";

/// The priority values, highest first: the options of the `Priority` issue field.
pub const PRIORITIES: [&str; 4] = ["Urgent", "High", "Medium", "Low"];
/// The effort values, smallest first so the cheapest work comes first: the options of the `Effort` issue field.
pub const EFFORTS: [&str; 3] = ["Low", "Medium", "High"];
/// The heading an issue's body answers whether the change reaches consumer repositories under.
pub const IMPACT: &str = "Consumer impact";
/// The heading an issue's body lists the binary, testable criteria that decide when it can be closed under.
pub const ACCEPTANCE: &str = "Acceptance criteria";
/// The heading an issue's body names the observable outcome, and any issue-specific gates, under.
pub const SATISFACTION: &str = "Conditions of satisfaction";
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
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Issue {
    /// The GraphQL node id, which the pin mutation takes.
    pub id: String,
    pub number: u64,
    pub title: String,
    pub url: String,
    /// The date part of `createdAt`, which is what orders two issues of the same priority and effort.
    pub opened: String,
    /// The native issue type: `Bug`, `Feature`, `Task`, `Spike`, `Documentation`, `Question` or `Dashboard`.
    pub kind: Option<String>,
    /// The value of the `Priority` field.
    pub priority: Option<String>,
    /// The value of the `Effort` field.
    pub effort: Option<String>,
    /// Labels the type and the fields replaced, still on the issue, so a stale label is reported instead of ignored.
    pub retired: Vec<String>,
    /// The value of every other single-select issue field, by the field's name: what a readiness [`Gate`] reads.
    pub selects: BTreeMap<String, String>,
    /// The native issue Status, when the issue has one: what the status [`Gate`] reads.
    pub status: Option<Status>,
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
    /// Whether the body has a `## Consumer impact` section with an answer in it.
    pub impact: bool,
    /// Whether the body has a `## Acceptance criteria` section with at least one checkbox item in it.
    pub acceptance: bool,
    /// Whether the body has a `## Conditions of satisfaction` section with an answer in it.
    pub satisfaction: bool,
    /// Whether it carries [`HUMAN_LABEL`].
    pub needs_human: bool,
    /// The open issues that block it.
    pub blocked_by: Vec<u64>,
    /// The open pull requests that close it, or whose description names it with `Refs`.
    pub pull_requests: Vec<u64>,
    /// The merged pull requests of this repository whose description says `Refs #N` for it, closes nothing for it and
    /// lists no `Remaining:` work.
    pub merged_refs: Vec<u64>,
    /// Whether its acceptance criteria hold at least one checkbox and every one is ticked.
    pub ticked: bool,
    /// How many sub-issues it has.
    pub sub_issues: u64,
    /// How many of its sub-issues are open.
    pub open_sub_issues: u64,
    /// The remote branches named `<type>/<issue>-<slug>` for it.
    pub branches: Vec<String>,
    /// Whether it is pinned on the issues page.
    pub pinned: bool,
    /// The body, when it starts with [`MARKER`]: this issue is the published page, not work, so the order and the checks
    /// leave it out.
    pub page: Option<String>,
    /// Whether it is Renovate's Dependency Dashboard: a non-work issue, so the order and the checks leave it out.
    pub dashboard: bool,
}

impl Issue {
    pub fn is_open(&self) -> bool {
        self.state == "OPEN"
    }

    /// Whether it lacks the type or either field, so it cannot be ranked.
    pub fn is_missing_a_field(&self) -> bool {
        self.kind.is_none() || self.priority.is_none() || self.effort.is_none()
    }

    /// Whether it is not work: an issue of type [`DASHBOARD_TYPE`], the published page or Renovate's Dependency Dashboard.
    pub fn is_non_work(&self) -> bool {
        self.page.is_some() || self.dashboard || self.kind.as_deref() == Some(DASHBOARD_TYPE)
    }
}

/// Runs one command and returns its stdout, or its stderr as the error.
fn run(program: &str, root: &Path, args: &[&str]) -> Result<String, String> {
    let output = std::process::Command::new(program)
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The `owner/name` of the repository `gh` resolves from `root` (or from `GH_REPO`).
///
/// # Errors
/// Returns an error when `gh repo view` fails or its output is not `owner/name`.
pub fn repository(root: &Path, program: &str) -> Result<(String, String), String> {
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
    Ok((owner.to_owned(), name.to_owned()))
}

/// Reads the issues from a saved payload (relative to `root`): the whole GraphQL response or its `nodes` array.
///
/// # Errors
/// Returns an error when the payload file cannot be read or is not a valid payload of issues.
pub fn load(root: &Path, file: &str) -> Result<Vec<Issue>, String> {
    let path = if Path::new(file).is_absolute() {
        Path::new(file).to_path_buf()
    } else {
        root.join(file)
    };
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_issues(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Reads every issue of `owner/name` with `gh api graphql`, one page at a time.
///
/// # Errors
/// Returns an error when `gh api graphql` fails, a page cannot be parsed, or the read exceeds [`MAX_PAGES`] pages.
pub fn from_gh(root: &Path, program: &str, owner: &str, name: &str) -> Result<Vec<Issue>, String> {
    let mut issues = issue_pages(root, program, owner, name)?;
    for entry in shipped::reference_pages(root, program, owner, name)? {
        let number = entry.get("number").and_then(Value::as_u64);
        if let Some(issue) = issues.iter_mut().find(|issue| Some(issue.number) == number) {
            shipped::read_references(&entry, issue);
        }
    }
    let branches = branch_pages(root, program, owner, name)?;
    attach_branches(&mut issues, &branches);
    Ok(issues)
}

/// Runs `query` for `owner/name` with `gh api graphql`, from the page after `after` when there is a cursor.
fn graphql(
    root: &Path,
    program: &str,
    query: &str,
    (owner, name): (&str, &str),
    after: Option<&str>,
) -> Result<String, String> {
    let mut args = vec![
        "api".to_owned(),
        "graphql".to_owned(),
        "-f".to_owned(),
        format!("query={query}"),
        "-f".to_owned(),
        format!("owner={owner}"),
        "-f".to_owned(),
        format!("name={name}"),
    ];
    if let Some(cursor) = after {
        args.push("-f".to_owned());
        args.push(format!("after={cursor}"));
    }
    let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
    run(program, root, &borrowed)
}

/// Every branch name of `owner/name`, one page at a time.
fn branch_pages(
    root: &Path,
    program: &str,
    owner: &str,
    name: &str,
) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    let mut after: Option<String> = None;
    for _ in 0..MAX_PAGES {
        let text = graphql(
            root,
            program,
            BRANCHES_QUERY,
            (owner, name),
            after.as_deref(),
        )
        .map_err(|e| format!("gh api graphql (branches): {e}"))?;
        let value: Value =
            serde_json::from_str(&text).map_err(|e| format!("branches: not JSON: {e}"))?;
        let (page, next) = parse_branches(&value);
        names.extend(page);
        match next {
            Some(cursor) => after = Some(cursor),
            None => return Ok(names),
        }
    }
    Err(format!(
        "gh api graphql: more than {MAX_PAGES} pages of branches, so the read was stopped rather than left to run on"
    ))
}

/// Every issue of `owner/name`, one page at a time.
fn issue_pages(root: &Path, program: &str, owner: &str, name: &str) -> Result<Vec<Issue>, String> {
    let mut issues = Vec::new();
    let mut after: Option<String> = None;
    for _ in 0..MAX_PAGES {
        let text = graphql(root, program, QUERY, (owner, name), after.as_deref()).map_err(|e| {
            format!("gh api graphql: {e}\nInstall the GitHub CLI, or save the query's JSON and pass --issues <file>")
        })?;
        let (page, next) = parse_page(&text)?;
        issues.extend(page);
        match next {
            Some(cursor) => after = Some(cursor),
            None => return Ok(issues),
        }
    }
    Err(format!(
        "gh api graphql: more than {MAX_PAGES} pages of issues, so the read was stopped rather than left to run on"
    ))
}

/// One GraphQL page: its issues and, when there is one, the cursor of the next page.
///
/// # Errors
/// Returns an error when the text is not JSON, is not a GraphQL payload with a `nodes` array, or an entry is invalid.
pub fn parse_page(text: &str) -> Result<(Vec<Issue>, Option<String>), String> {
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

/// Turns a saved payload into issues. It takes either the whole GraphQL response or the `nodes` array, so `--issues`
/// reads what a person saved from `gh api graphql` without editing it.
///
/// # Errors
/// Returns an error when the text is not JSON, is not a node array or GraphQL page, or an entry is invalid.
pub fn parse_issues(text: &str) -> Result<Vec<Issue>, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
    if let Some(nodes) = value.as_array() {
        return parse_nodes(&Value::Array(nodes.clone()));
    }
    let (mut issues, _) = parse_page(text)?;
    attach_branches(&mut issues, &parse_branches(&value).0);
    Ok(issues)
}

fn text(entry: &Value, key: &str) -> String {
    entry
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The numbers of the open entries of a connection, such as `blockedBy` or `closedByPullRequestsReferences`.
fn open_numbers(entry: &Value, pointer: &str) -> Vec<u64> {
    entry
        .pointer(pointer)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|node| node.get("state").and_then(Value::as_str) == Some("OPEN"))
        .filter_map(|node| node.get("number").and_then(Value::as_u64))
        .collect()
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
        let body = entry.get("body").and_then(Value::as_str);
        let title = text(entry, "title");
        let mut issue = Issue {
            id: text(entry, "id"),
            number,
            dashboard: is_dashboard(&title, body),
            title,
            url: text(entry, "url"),
            opened: entry
                .get("createdAt")
                .and_then(Value::as_str)
                .map(|created| created.chars().take(10).collect())
                .unwrap_or_default(),
            kind: entry
                .pointer("/issueType/name")
                .and_then(Value::as_str)
                .map(str::to_owned),
            status: read_status(entry),
            state: entry
                .get("state")
                .and_then(Value::as_str)
                .unwrap_or("OPEN")
                .to_owned(),
            state_reason: entry
                .get("stateReason")
                .and_then(Value::as_str)
                .map(str::to_owned),
            not_doing: body.and_then(|body| marker(body, NOT_DOING)),
            successor: body.and_then(|body| marker(body, SUPERSEDED)),
            impact: body.is_some_and(has_impact),
            acceptance: body.is_some_and(has_acceptance),
            ticked: body.is_some_and(shipped::all_ticked),
            satisfaction: body.is_some_and(has_satisfaction),
            blocked_by: open_numbers(entry, "/blockedBy/nodes"),
            pull_requests: open_numbers(entry, "/closedByPullRequestsReferences/nodes"),
            pinned: entry
                .get("isPinned")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            page: body
                .filter(|body| body.trim_start().starts_with(MARKER))
                .map(str::to_owned),
            ..Issue::default()
        };
        shipped::read_references(entry, &mut issue);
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
            if name == HUMAN_LABEL {
                issue.needs_human = true;
            }
        }
        read_fields(entry, &mut issue);
        issues.push(issue);
    }
    Ok(issues)
}

/// Reads the native Status of `entry`: its name and its category key, or `None` when either is missing.
fn read_status(entry: &Value) -> Option<Status> {
    Some(Status {
        name: entry.pointer("/status/name")?.as_str()?.to_owned(),
        key: entry.pointer("/status/category/key")?.as_str()?.to_owned(),
    })
}

/// Reads the single-select issue field values of `entry`: `Priority` and `Effort` onto their axes, reporting a value the
/// axis does not offer, and every other field into [`Issue::selects`]. An empty value is unset.
fn read_fields(entry: &Value, issue: &mut Issue) {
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
        let (axis, slot): (&[&str], &mut Option<String>) = match name {
            "Priority" => (&PRIORITIES, &mut issue.priority),
            "Effort" => (&EFFORTS, &mut issue.effort),
            _ => {
                issue.selects.insert(name.to_owned(), value.to_owned());
                continue;
            }
        };
        *slot = Some(value.to_owned());
        if !axis.contains(&value) {
            issue
                .unknown
                .push(format!("{name} {value:?} is not a value the field offers"));
        }
    }
}

/// Whether `title` and `body` identify Renovate's pinned Dependency Dashboard: the fixed title together with Renovate's
/// dashboard sentence or its docs link. A title alone is not enough, so an ordinary issue cannot borrow the exemption.
fn is_dashboard(title: &str, body: Option<&str>) -> bool {
    title.trim() == DASHBOARD_TITLE
        && body
            .is_some_and(|body| body.contains(DASHBOARD_SIGNATURE) || body.contains(DASHBOARD_DOCS))
}

/// The value a line beginning with `marker` gives, with backticks and surrounding whitespace stripped, so the marker may be
/// written as prose or as code.
pub fn marker(body: &str, marker: &str) -> Option<String> {
    body.lines()
        .find_map(|line| line.trim().strip_prefix(marker))
        .map(|rest| rest.trim().trim_matches('`').trim().to_owned())
        .filter(|value| !value.is_empty())
}

/// The trimmed lines after the first heading of level 2 or deeper that names `heading`, up to the next heading. `None`
/// when the body has no such heading.
fn section_lines<'a>(body: &'a str, heading: &str) -> Option<Vec<&'a str>> {
    let mut lines = body.lines().map(str::trim);
    let found = lines.by_ref().any(|line| {
        line.starts_with("##")
            && line
                .trim_start_matches('#')
                .trim()
                .eq_ignore_ascii_case(heading)
    });
    if !found {
        return None;
    }
    Some(lines.take_while(|line| !line.starts_with('#')).collect())
}

/// Whether the section under `heading` has a line that says something. A horizontal rule or a `_Generated by ..._`
/// footer is not an answer; `None: <reason>` is.
fn section_has_answer(body: &str, heading: &str) -> bool {
    section_lines(body, heading).is_some_and(|lines| {
        lines.iter().any(|line| {
            !line.is_empty()
                && !line.chars().all(|c| c == '-')
                && !line.starts_with("_Generated by")
        })
    })
}

/// Whether a trimmed line is a Markdown task-list item, checked or unchecked.
fn is_checkbox(line: &str) -> bool {
    ["- [ ]", "- [x]", "- [X]", "* [ ]", "* [x]", "* [X]"]
        .iter()
        .any(|item| line.starts_with(item))
}

/// Whether `body` has a `Consumer impact` heading (level 2 or deeper) followed, before the next heading, by a line that
/// says something. A horizontal rule or a `_Generated by ..._` footer is not an answer; `None: <reason>` is.
pub fn has_impact(body: &str) -> bool {
    section_has_answer(body, IMPACT)
}

/// Whether `body` has an `Acceptance criteria` heading (level 2 or deeper) whose section holds at least one Markdown
/// checkbox item, `- [ ]` or `- [x]`. Prose alone is not a list of criteria.
pub fn has_acceptance(body: &str) -> bool {
    section_lines(body, ACCEPTANCE).is_some_and(|lines| lines.iter().any(|line| is_checkbox(line)))
}

/// Whether `body` has a `Conditions of satisfaction` heading (level 2 or deeper) followed, before the next heading, by a
/// line that says something. A horizontal rule or a `_Generated by ..._` footer is not an answer.
pub fn has_satisfaction(body: &str) -> bool {
    section_has_answer(body, SATISFACTION)
}

/// Priority, then effort, then the oldest first, then the number so two issues of one day never swap.
pub fn sorted(mut issues: Vec<Issue>) -> Vec<Issue> {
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

/// The issue number a branch name `<type>/<issue>-<slug>` serves, or `None` for any other name (`main`, a bot's branch, a
/// branch that does not follow the convention). It is the pattern of `.github/scripts/check-branch-issue.sh`.
pub fn branch_issue(branch: &str) -> Option<u64> {
    let (kind, rest) = branch.split_once('/')?;
    if !BRANCH_TYPES.contains(&kind) {
        return None;
    }
    let (number, slug) = rest.split_once('-')?;
    let mut chars = slug.chars();
    let slug_ok = chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if !slug_ok || !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    number.parse().ok()
}

/// Gives each issue the branches that name it.
fn attach_branches(issues: &mut [Issue], names: &[String]) {
    for name in names {
        let Some(number) = branch_issue(name) else {
            continue;
        };
        if let Some(issue) = issues.iter_mut().find(|issue| issue.number == number) {
            issue.branches.push(name.clone());
        }
    }
}

/// The branch names in a GraphQL payload's `refs` page, and the cursor of the next page when there is one.
fn parse_branches(value: &Value) -> (Vec<String>, Option<String>) {
    let page = value
        .pointer("/data/repository/refs")
        .or_else(|| value.pointer("/repository/refs"));
    let names = page
        .and_then(|page| page.get("nodes"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|node| node.get("name").and_then(Value::as_str))
        .map(str::to_owned)
        .collect();
    let next = page
        .filter(|page| {
            page.pointer("/pageInfo/hasNextPage")
                .and_then(Value::as_bool)
                == Some(true)
        })
        .and_then(|page| page.pointer("/pageInfo/endCursor").and_then(Value::as_str))
        .map(str::to_owned);
    (names, next)
}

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
pub fn render_page(issues: &[Issue], gate: &Gate) -> Result<String, String> {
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

    let mut page = template::render(NAME, TEMPLATE, &context).map_err(|e| e.to_string())?;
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
const PILL_BASE: &str =
    "https://raw.githubusercontent.com/pantheon-org/pantheon-scaffold/main/docs/assets/pills";

/// The values that have a pill image, per axis. A value outside the list is shown as plain text.
const PILLS: [(&str, &[&str]); 2] = [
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
fn pill_file(axis: &str, value: &str) -> Option<String> {
    let (_, known) = PILLS.iter().find(|(name, _)| *name == axis)?;
    known
        .contains(&value)
        .then(|| format!("{axis}-{}.svg", value.to_lowercase()))
}

/// A table cell for `value` on `axis`: the pill image, with the value as its alt text, or `—` when it is unset, or the
/// plain value when it has no pill (a value the field no longer offers is kept and reported, never hidden).
fn pill(axis: &str, value: Option<&str>) -> String {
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

/// What `publish` did, or would do with `--dry-run`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Unchanged(u64),
    Updated(u64),
    Created(u64),
}

/// The issue that holds the page: the oldest open issue whose body starts with [`MARKER`].
pub fn page_issue(issues: &[Issue]) -> Option<&Issue> {
    issues
        .iter()
        .filter(|issue| issue.is_open() && issue.page.is_some())
        .min_by_key(|issue| issue.number)
}

/// Two bodies are the same page when they differ only in line endings or trailing whitespace, which GitHub may add.
fn same_page(a: &str, b: &str) -> bool {
    let normal = |text: &str| text.replace("\r\n", "\n").trim_end().to_owned();
    normal(a) == normal(b)
}

/// Writes `page` into the page issue of `owner/name`: nothing when the body is already the page, an edit when it is not,
/// and a new issue when there is none. A page issue that is not pinned is pinned; a pin GitHub refuses (three issues are
/// already pinned, or the token cannot) is a warning on `err`, not a failure, because the page is still written.
///
/// # Errors
/// Returns an error when the page is longer than [`MAX_BODY`] characters, `gh api` fails, or the response to creating the issue does not name its number.
pub fn publish(
    root: &Path,
    program: &str,
    (owner, name): (&str, &str),
    issues: &[Issue],
    page: &str,
    err: &mut dyn Write,
) -> Result<Outcome, String> {
    if page.chars().count() > MAX_BODY {
        return Err(format!(
            "the page is {} characters, more than the {MAX_BODY} GitHub accepts in an issue body",
            page.chars().count()
        ));
    }
    let endpoint = format!("repos/{owner}/{name}/issues");
    let body = format!("body={page}");
    let (outcome, id, pinned) = match page_issue(issues) {
        Some(existing) => {
            let current = existing.page.as_deref().unwrap_or_default();
            let outcome = if same_page(current, page) {
                Outcome::Unchanged(existing.number)
            } else {
                let path = format!("{endpoint}/{}", existing.number);
                run(
                    program,
                    root,
                    &["api", "-X", "PATCH", &path, "-f", &body, "--jq", ".number"],
                )
                .map_err(|e| format!("gh api PATCH {path}: {e}"))?;
                Outcome::Updated(existing.number)
            };
            (outcome, existing.id.clone(), existing.pinned)
        }
        None => {
            let title = format!("title={TITLE}");
            let created = run(
                program,
                root,
                &[
                    "api",
                    "-X",
                    "POST",
                    &endpoint,
                    "-f",
                    &title,
                    "-f",
                    &body,
                    "--jq",
                    ".number, .node_id",
                ],
            )
            .map_err(|e| format!("gh api POST {endpoint}: {e}"))?;
            let mut lines = created.lines();
            let number = lines
                .next()
                .and_then(|line| line.trim().parse::<u64>().ok())
                .ok_or_else(|| {
                    format!(
                        "gh api POST {endpoint}: expected the new issue's number, got {created:?}"
                    )
                })?;
            let id = lines.next().unwrap_or_default().trim().to_owned();
            (Outcome::Created(number), id, false)
        }
    };
    if !pinned {
        let pin = run(
            program,
            root,
            &[
                "api",
                "graphql",
                "-f",
                &format!("query={PIN}"),
                "-f",
                &format!("id={id}"),
            ],
        );
        if let Err(message) = pin {
            let _ = writeln!(
                err,
                "warning: the backlog page was written but not pinned ({message}); pin it by hand from the issue's sidebar"
            );
        }
    }
    type_dashboards(root, program, (owner, name), issues, err);
    Ok(outcome)
}

/// The open Renovate dashboards whose type is not [`DASHBOARD_TYPE`]: the ones `publish` types.
fn untyped_dashboards(issues: &[Issue]) -> impl Iterator<Item = &Issue> {
    issues.iter().filter(|issue| {
        issue.is_open() && issue.dashboard && issue.kind.as_deref() != Some(DASHBOARD_TYPE)
    })
}

/// Gives each open Renovate dashboard the type [`DASHBOARD_TYPE`] (#435), because Renovate cannot set an issue type. Where the
/// repository has no such type nothing is sent; a type GitHub refuses, or drops (it ignores a type change from a token without
/// push access), is a warning on `err`, not a failure, because the page is still written. Only the type is sent, never a body.
fn type_dashboards(
    root: &Path,
    program: &str,
    (owner, name): (&str, &str),
    issues: &[Issue],
    err: &mut dyn Write,
) {
    let targets: Vec<&Issue> = untyped_dashboards(issues).collect();
    if targets.is_empty() {
        return;
    }
    let types_path = format!("repos/{owner}/{name}/issue-types");
    let types = match run(program, root, &["api", &types_path, "--jq", ".[].name"]) {
        Ok(types) => types,
        Err(message) => {
            let _ = writeln!(
                err,
                "warning: the issue types could not be read ({message}), so the Dependency Dashboard was not given the type {DASHBOARD_TYPE}"
            );
            return;
        }
    };
    if !types.lines().any(|t| t.trim() == DASHBOARD_TYPE) {
        return;
    }
    let field = format!("type={DASHBOARD_TYPE}");
    for issue in targets {
        let path = format!("repos/{owner}/{name}/issues/{}", issue.number);
        let set = run(
            program,
            root,
            &[
                "api",
                "-X",
                "PATCH",
                &path,
                "-f",
                &field,
                "--jq",
                ".type.name // empty",
            ],
        );
        match set {
            Ok(kind) if kind.trim() == DASHBOARD_TYPE => {}
            Ok(_) => {
                let _ = writeln!(
                    err,
                    "warning: GitHub did not set the type of #{}: it drops a type change from a token without push access, so give the workflow contents: write or set {DASHBOARD_TYPE} by hand",
                    issue.number
                );
            }
            Err(message) => {
                let _ = writeln!(
                    err,
                    "warning: the type of #{} was not set ({message}); set {DASHBOARD_TYPE} by hand from the issue's sidebar",
                    issue.number
                );
            }
        }
    }
}

/// What the runner's `backlog` command asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Print the backlog page.
    Render,
    /// Write the backlog page to its issue.
    Publish,
}

/// One parsed `backlog` command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request<'a> {
    pub action: Action,
    /// A saved payload of issues, read instead of the tracker.
    pub source: Option<&'a str>,
    /// Print the page and say what a publish would do, writing nothing.
    pub dry_run: bool,
    /// Whether only ready issues are ranked.
    pub gate: Gate,
}

/// Runs the parsed `backlog` command: `Render` prints the page; `Publish` writes it to the page issue, or with
/// `dry_run` prints it and says what it would do. Under a [`Gate`] it warns when no issue carries a value for the field. Returns the exit code: 0 done, 1 an error, 2 usage.
///
/// # Panics
///
/// Panics if the repository owner and name were not read when publishing, an internal invariant: publishing always reads the repository.
pub fn command(
    request: &Request,
    root: &Path,
    program: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let Request {
        action,
        source,
        dry_run,
        gate,
    } = request;
    let (action, source, dry_run) = (*action, *source, *dry_run);
    let result = (|| -> Result<Option<Outcome>, String> {
        let writes = action == Action::Publish && !dry_run;
        let repo = if source.is_none() || writes {
            Some(repository(root, program)?)
        } else {
            None
        };
        let issues = match (source, &repo) {
            (Some(file), _) => load(root, file)?,
            (None, Some((owner, name))) => from_gh(root, program, owner, name)?,
            (None, None) => unreachable!("a repository is read when there is no saved payload"),
        };
        if let Some(warning) = gate.unseen(&issues) {
            let _ = writeln!(err, "{warning}");
        }
        let page = render_page(&issues, gate)?;
        if action == Action::Render || dry_run {
            let _ = write!(out, "{page}");
            if dry_run {
                let target = match page_issue(&issues) {
                    Some(existing)
                        if same_page(existing.page.as_deref().unwrap_or_default(), &page) =>
                    {
                        format!("would leave #{} as it is", existing.number)
                    }
                    Some(existing) => format!("would update #{}", existing.number),
                    None => "would create and pin a new issue".to_owned(),
                };
                let _ = writeln!(err, "dry run: {target}");
                for dashboard in untyped_dashboards(&issues) {
                    let _ = writeln!(
                        err,
                        "dry run: would set the type {DASHBOARD_TYPE} on #{} where the repository has it",
                        dashboard.number
                    );
                }
            }
            return Ok(None);
        }
        let (owner, name) = repo.expect("publish reads the repository");
        publish(root, program, (&owner, &name), &issues, &page, err).map(Some)
    })();
    match result {
        Ok(None) => 0,
        Ok(Some(outcome)) => {
            let line = match outcome {
                Outcome::Unchanged(n) => format!("#{n} already shows the backlog; nothing written"),
                Outcome::Updated(n) => format!("updated the backlog in #{n}"),
                Outcome::Created(n) => format!("created the backlog issue #{n}"),
            };
            let _ = writeln!(out, "{line}");
            0
        }
        Err(message) => {
            let _ = writeln!(err, "{message}");
            1
        }
    }
}

#[cfg(test)]
mod tests;
