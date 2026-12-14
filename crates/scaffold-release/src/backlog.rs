//! The backlog page. The labels on the open issues are the source of truth — `priority: now|next|later`
//! and `effort: small|half-day|days` — and `docs/backlog.md` is rendered from the tracker, so the page
//! cannot disagree with the issues it lists.
//!
//! `check` fails when an open issue carries neither label, which is the state of an issue nobody has read
//! yet. It also fails when an issue was closed as not planned and names neither a `docs/not-doing.yaml`
//! entry nor the issue that supersedes it, because an outcome recorded nowhere is indistinguishable from
//! work that was done. The order is computed from the labels — priority, then effort, then age — and not
//! stored, so it cannot go stale on its own. Nothing here reads the clock except the date stamped on the
//! page.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use scaffold_core::template;
use serde_json::{Map, Value, json};

use crate::not_doing;

/// The file `render --write` writes.
pub const PAGE: &str = "docs/backlog.md";

const TEMPLATE: &str = include_str!("../assets/backlog.md.j2");
const USAGE: &str = "usage: scaffold-release backlog <render | check> [--issues <file>] [--write]";
/// What `gh issue list` is asked for. `--issues` takes a saved copy of the same payload. The state is read because
/// `check` reports on the closed issues too, and the body because a not-planned close names its entry there.
const FIELDS: &str = "number,title,url,createdAt,labels,state,stateReason,body";
/// The line an issue closed as not planned carries, naming the record that explains the refusal.
const MARKER: &str = "Not-doing:";
/// The line an issue closed as not planned carries when it is a redirect rather than a refusal: the issue that does the work.
/// A duplicate is not a decision not to do something, so it does not belong in the not-doing record.
const SUPERSEDED: &str = "Superseded-by:";

/// The priorities, highest first.
pub const PRIORITIES: [&str; 3] = ["now", "next", "later"];
/// The efforts, smallest first.
pub const EFFORTS: [&str; 3] = ["small", "half-day", "days"];

/// One issue, as far as the page and the checks need it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub number: u64,
    pub title: String,
    pub url: String,
    /// The date part of `createdAt`, which is what orders two issues of the same priority and effort.
    pub opened: String,
    pub priority: Option<String>,
    pub effort: Option<String>,
    /// Labels that name the axis but no value it has, so a typo is reported instead of silently unranked.
    pub unknown: Vec<String>,
    /// `OPEN` or `CLOSED`. A payload written before the state was read is taken as open, which is what the page shows.
    pub state: String,
    /// Why a closed issue was closed: `COMPLETED` or `NOT_PLANNED`.
    pub state_reason: Option<String>,
    /// The not-doing entry a `NOT_PLANNED` close names, when it names one.
    pub not_doing: Option<String>,
    /// The issue a `NOT_PLANNED` close redirects to, when the close is a duplicate or a supersession rather than a refusal.
    pub successor: Option<String>,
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

/// `render` prints the page, `render --write` writes [`PAGE`], `check` reports what is unrated.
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
            let page = match render_page(&open, &today()) {
                Ok(page) => page,
                Err(message) => {
                    let _ = writeln!(err, "{message}");
                    return 1;
                }
            };
            if !options.write {
                let _ = write!(out, "{page}");
                return 0;
            }
            match std::fs::write(root.join(PAGE), page) {
                Ok(()) => {
                    let _ = writeln!(out, "wrote {PAGE} ({} {})", open.len(), plural(open.len()));
                    0
                }
                Err(e) => {
                    let _ = writeln!(err, "{PAGE}: {e}");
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
                    "every open issue carries a priority and an effort ({open} {}), and every not-planned close is recorded",
                    plural(open)
                );
                return 0;
            }
            for problem in &problems {
                let _ = writeln!(err, "{problem}");
            }
            let _ = writeln!(
                err,
                "{} problem(s); run `cargo run -p scaffold-release -- backlog render --write` after rating them",
                problems.len()
            );
            1
        }
    }
}

#[derive(Debug)]
struct Options {
    issues: Option<String>,
    write: bool,
}

/// Splits `<render | check>` from its flags. The first argument is the action, so a missing one is usage.
fn parse_args(args: &[&str]) -> Result<(&'static str, Options), String> {
    let (action, rest) = match args.split_first() {
        Some((&"render", rest)) => ("render", rest),
        Some((&"check", rest)) => ("check", rest),
        _ => return Err(USAGE.to_owned()),
    };
    let mut options = Options {
        issues: None,
        write: false,
    };
    let mut rest = rest.iter();
    while let Some(argument) = rest.next() {
        match *argument {
            "--write" => options.write = true,
            "--issues" => match rest.next() {
                Some(file) => options.issues = Some((*file).to_owned()),
                None => return Err(format!("--issues needs a file\n{USAGE}")),
            },
            other => return Err(format!("unknown argument {other:?}\n{USAGE}")),
        }
    }
    Ok((action, options))
}

/// Reads the open issues from `gh`, or from a saved payload given with `--issues`.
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

/// Runs `gh issue list` and reads what it prints. The program is a parameter so a test can point the same code at a script
/// that fails, which is the only way to reach the refusal without breaking the real `gh` for every other test.
fn from_gh(root: &Path, program: &str) -> Result<Vec<Issue>, String> {
    let output = std::process::Command::new(program)
        .args(["issue", "list", "--state", "all", "--limit", "500", "--json", FIELDS])
        .current_dir(root)
        .output()
        .map_err(|e| {
            format!("gh issue list: {e}\nInstall the GitHub CLI, or save `gh issue list --json {FIELDS}` and pass --issues <file>")
        })?;
    if !output.status.success() {
        return Err(format!(
            "gh issue list: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    parse_issues(&String::from_utf8_lossy(&output.stdout))
}

/// Turns a `gh issue list` payload into issues. The axis is read from the label names, so the labels
/// themselves are the data and this module holds only their vocabulary.
fn parse_issues(text: &str) -> Result<Vec<Issue>, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
    let array = value
        .as_array()
        .ok_or("expected a JSON array of issues, as `gh issue list --json` prints")?;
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
            priority: None,
            effort: None,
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
        };
        for label in entry
            .get("labels")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(name) = label.get("name").and_then(Value::as_str) else {
                continue;
            };
            if let Some(value) = name.strip_prefix("priority: ") {
                if PRIORITIES.contains(&value) {
                    issue.priority = Some(value.to_owned());
                } else {
                    issue.unknown.push(name.to_owned());
                }
            } else if let Some(value) = name.strip_prefix("effort: ") {
                if EFFORTS.contains(&value) {
                    issue.effort = Some(value.to_owned());
                } else {
                    issue.unknown.push(name.to_owned());
                }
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

/// One message per issue that cannot be accounted for, naming the label, the entry or the successor it is missing.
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
        if issue.priority.is_none() {
            problems.push(format!(
                "#{}: no `priority:` label, so it cannot be ranked ({})",
                issue.number,
                PRIORITIES.join(", ")
            ));
        }
        if issue.effort.is_none() {
            problems.push(format!(
                "#{}: no `effort:` label, so its cost is unknown ({})",
                issue.number,
                EFFORTS.join(", ")
            ));
        }
        for label in &issue.unknown {
            problems.push(format!(
                "#{}: {label:?} names no value the axis has",
                issue.number
            ));
        }
    }
    problems
}

/// The page. `date` is passed in so a test renders the same page twice.
fn render_page(issues: &[Issue], date: &str) -> Result<String, String> {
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
            "title": format!("priority: {priority}"),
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
    context.insert("date".to_owned(), json!(date));
    context.insert("total".to_owned(), json!(sorted.len()));
    context.insert("incomplete".to_owned(), json!(incomplete));
    context.insert("groups".to_owned(), Value::Array(groups));
    context.insert("unranked".to_owned(), Value::Array(unranked));

    let mut page = template::render(PAGE, TEMPLATE, &context).map_err(|e| e.to_string())?;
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
        "title": one_line(&issue.title),
        "effort": match issue.effort.as_deref() {
            Some(effort) => format!("effort: {effort}"),
            None => "—".to_owned(),
        },
    })
}

/// Today in UTC as `YYYY-MM-DD`. The only clock read in this module, and only `render` uses it.
fn today() -> String {
    let date = time::OffsetDateTime::now_utc().date();
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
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
            priority: priority.map(str::to_owned),
            effort: effort.map(str::to_owned),
            unknown: Vec::new(),
            state: "OPEN".to_owned(),
            state_reason: None,
            not_doing: None,
            successor: None,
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
            issue(1, Some("later"), Some("small"), "2026-01-01"),
            issue(2, Some("now"), Some("days"), "2026-01-01"),
            issue(3, Some("now"), Some("small"), "2026-02-01"),
            issue(4, Some("now"), Some("small"), "2026-01-01"),
        ]);
        let numbers: Vec<u64> = sorted.iter().map(|issue| issue.number).collect();
        assert_eq!(numbers, [4, 3, 2, 1]);
    }

    #[test]
    fn an_issue_with_no_priority_is_unranked_and_counted() {
        let page =
            render_page(&[issue(7, None, Some("small"), "2026-01-01")], "2026-12-14").unwrap();
        assert!(page.contains("## No priority (1)"), "{page}");
        assert!(page.contains("1 open,\n1 missing a label"), "{page}");
        assert!(page.contains("[#7]"), "{page}");
    }

    #[test]
    fn a_missing_effort_is_a_dash_and_still_counts_as_incomplete() {
        let page = render_page(&[issue(8, Some("now"), None, "2026-01-01")], "2026-12-14").unwrap();
        assert!(
            page.contains("| [#8](https://example.com/8) | — |"),
            "{page}"
        );
        assert!(page.contains("1 missing a label"), "{page}");
        assert!(!page.contains("## No priority"), "{page}");
    }

    #[test]
    fn a_title_is_one_table_cell() {
        let mut with_pipe = issue(9, Some("now"), Some("small"), "2026-01-01");
        with_pipe.title = "a | b\nc".to_owned();
        let page = render_page(&[with_pipe], "2026-12-14").unwrap();
        assert!(page.contains("| a \\| b c |"), "{page}");
    }

    #[test]
    fn the_page_is_the_same_every_render() {
        let issues = vec![
            issue(2, Some("next"), Some("days"), "2026-02-01"),
            issue(1, Some("now"), None, "2026-01-01"),
        ];
        let first = render_page(&issues, "2026-12-14").unwrap();
        let second = render_page(&issues, "2026-12-14").unwrap();
        assert_eq!(first, second);
        assert!(first.ends_with("|\n"), "{first:?}");
    }

    #[test]
    fn the_groups_are_the_ones_with_issues() {
        let issues = vec![
            issue(1, Some("now"), Some("small"), "2026-01-01"),
            issue(2, Some("later"), Some("days"), "2026-01-01"),
        ];
        let page = render_page(&issues, "2026-12-14").unwrap();
        let headings: Vec<&str> = page
            .lines()
            .filter(|line| line.starts_with("## "))
            .collect();
        assert_eq!(headings, ["## priority: now (1)", "## priority: later (1)"]);
        assert_eq!(lines(&page).len(), 2);
    }

    #[test]
    fn check_names_the_label_an_issue_is_missing() {
        let problems = problems(
            &[
                issue(4, None, Some("small"), "2026-01-01"),
                issue(5, Some("now"), None, "2026-01-01"),
            ],
            &BTreeSet::new(),
        );
        assert_eq!(problems.len(), 2);
        assert!(
            problems[0].starts_with("#4: no `priority:` label"),
            "{problems:?}"
        );
        assert!(
            problems[1].starts_with("#5: no `effort:` label"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_label_with_no_value_is_reported_not_ignored() {
        let payload = r#"[{"number":6,"title":"t","url":"u","createdAt":"2026-12-14T01:00:00Z","labels":[{"name":"priority: urgent"},{"name":"effort: small"}]}]"#;
        let issues = parse_issues(payload).unwrap();
        assert_eq!(issues[0].effort.as_deref(), Some("small"));
        assert_eq!(issues[0].priority, None);
        assert_eq!(issues[0].unknown, ["priority: urgent"]);
        assert_eq!(problems(&issues, &BTreeSet::new()).len(), 2);
    }

    #[test]
    fn a_saved_payload_is_read_as_gh_prints_it() {
        let payload = r#"[
          {"number":319,"title":"feat(triage): rate issues","url":"https://github.com/o/r/issues/319","createdAt":"2026-12-14T09:12:00Z","labels":[{"name":"enhancement"},{"name":"priority: now"},{"name":"effort: half-day"}]}
        ]"#;
        let issues = parse_issues(payload).unwrap();
        assert_eq!(
            issues,
            [Issue {
                number: 319,
                title: "feat(triage): rate issues".to_owned(),
                url: "https://github.com/o/r/issues/319".to_owned(),
                opened: "2026-12-14".to_owned(),
                priority: Some("now".to_owned()),
                effort: Some("half-day".to_owned()),
                unknown: Vec::new(),
                state: "OPEN".to_owned(),
                state_reason: None,
                not_doing: None,
                successor: None,
            }]
        );
    }

    #[test]
    fn a_payload_that_is_not_a_list_of_issues_is_refused() {
        assert!(parse_issues("{}").unwrap_err().contains("JSON array"));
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
    fn today_is_an_iso_date() {
        let today = today();
        assert_eq!(today.len(), 10, "{today}");
        assert_eq!(&today[4..5], "-", "{today}");
        assert_eq!(&today[7..8], "-", "{today}");
        assert_eq!(
            today.chars().filter(char::is_ascii_digit).count(),
            8,
            "{today}"
        );
    }

    #[test]
    fn a_gh_that_fails_is_an_error_carrying_its_stderr() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("gh");
        std::fs::write(&program, "#!/bin/sh\necho boom >&2\nexit 1\n").unwrap();
        crate::testutil::settle(&program);
        let error = from_gh(dir.path(), &program.display().to_string()).unwrap_err();
        assert!(error.contains("boom"), "{error}");
        assert!(error.starts_with("gh issue list:"), "{error}");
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
        assert!(!options.write);
    }
}
