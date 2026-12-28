//! Reading the issues and the branches from the tracker through `gh`, or from a saved payload.

use std::path::Path;

use serde_json::Value;

use super::{
    EFFORTS, HUMAN_LABEL, Issue, MARKER, NOT_DOING, PRIORITIES, RETIRED, SUPERSEDED, Status,
    has_acceptance, has_impact, has_satisfaction, marker, shipped,
};

/// The fixed title Renovate gives its pinned Dependency Dashboard issue.
const DASHBOARD_TITLE: &str = "Dependency Dashboard";
/// The opening line of Renovate's Dependency Dashboard body, which with the title identifies it as non-work.
const DASHBOARD_SIGNATURE: &str = "This issue lists Renovate updates and detected dependencies.";
/// The link Renovate's Dependency Dashboard body carries to its documentation.
const DASHBOARD_DOCS: &str = "https://docs.renovatebot.com/key-concepts/dashboard/";

/// The most pages of 100 issues one read follows, so a reply whose cursor never runs out cannot keep the read going for ever.
pub const MAX_PAGES: usize = 100;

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

/// Runs one command and returns its stdout, or its stderr as the error.
pub(super) fn run(program: &str, root: &Path, args: &[&str]) -> Result<String, String> {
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
pub(super) fn graphql(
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
