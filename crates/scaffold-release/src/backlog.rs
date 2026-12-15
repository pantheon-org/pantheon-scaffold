//! This repository's backlog checks. The order itself, and how the issues are read from the tracker, live in
//! `scaffold_core::backlog`, which the runner's `backlog render` and `backlog publish` use too; `render` here prints the
//! same page.
//!
//! `check` fails when an open issue has no type, no priority or no effort, which is the state of an issue
//! nobody has read yet, and when it still carries a label the type or the fields replaced. It also fails
//! when an issue was closed as not planned and names neither a `docs/not-doing.yaml` entry nor the issue
//! that supersedes it, because an outcome recorded nowhere is indistinguishable from work that was done. And it fails when
//! an open `Bug`, `Feature` or `Task` has no `## Consumer impact` section, because a change that reaches consumer
//! repositories must say how it is enforced, warned about and migrated (`.agents/rules/consumer-impact.md`).
//! The issue that holds the published page (its body starts with `scaffold_core::backlog::MARKER`) is not work, so it is
//! not checked.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use scaffold_core::backlog::{
    EFFORTS, IMPACT, Issue, NOT_DOING as MARKER, PRIORITIES, SUPERSEDED, load, render_page,
};

use crate::not_doing;

const USAGE: &str = "usage: scaffold-release backlog <render | check> [--issues <file>]";

/// The issue types the forms set. The first three exist in every account, the last three are this account's.
pub const TYPES: [&str; 6] = [
    "Bug",
    "Feature",
    "Task",
    "Spike",
    "Documentation",
    "Question",
];
/// The types that describe a change, and so must say whether it reaches consumers. A spike, a question or a documentation
/// fix produces evidence or prose, not a change to what renders.
pub const IMPACT_TYPES: [&str; 3] = ["Bug", "Feature", "Task"];

/// A refusal with nothing recorded is the state this check exists to make visible.
fn is_refusal(issue: &Issue) -> bool {
    !issue.is_open() && issue.state_reason.as_deref() == Some("NOT_PLANNED")
}

/// Reads the issues from a saved payload, or from `gh` when there is none.
fn read(root: &Path, source: Option<&str>) -> Result<Vec<Issue>, String> {
    match source {
        Some(file) => load(root, file),
        None => {
            let (owner, name) = scaffold_core::backlog::repository(root, "gh")?;
            scaffold_core::backlog::from_gh(root, "gh", &owner, &name)
        }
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
    let issues = match read(root, options.issues.as_deref()) {
        Ok(issues) => issues,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            return 1;
        }
    };
    match action {
        "render" => match render_page(&issues) {
            Ok(page) => {
                let _ = write!(out, "{page}");
                0
            }
            Err(message) => {
                let _ = writeln!(err, "{message}");
                1
            }
        },
        _ => {
            let entries = if issues.iter().any(is_refusal) {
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
                let open = issues
                    .iter()
                    .filter(|issue| issue.is_open() && issue.page.is_none())
                    .count();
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

/// One message per issue that cannot be accounted for, naming the type, the field, the entry or the successor it is missing.
fn problems(issues: &[Issue], entries: &BTreeSet<String>) -> Vec<String> {
    let mut problems = Vec::new();
    for issue in issues {
        if is_refusal(issue) {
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
        if !issue.is_open() || issue.page.is_some() {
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

fn plural(count: usize) -> &'static str {
    if count == 1 { "issue" } else { "issues" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scaffold_core::backlog::parse_issues;

    fn issue(number: u64, priority: Option<&str>, effort: Option<&str>, opened: &str) -> Issue {
        Issue {
            number,
            title: format!("issue {number}"),
            url: format!("https://example.com/{number}"),
            opened: opened.to_owned(),
            kind: Some("Task".to_owned()),
            priority: priority.map(str::to_owned),
            effort: effort.map(str::to_owned),
            state: "OPEN".to_owned(),
            impact: true,
            ..Issue::default()
        }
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
    fn a_retired_label_is_reported_not_ignored() {
        let payload = r#"{"data":{"repository":{"issues":{"nodes":[{"number":6,"title":"t","url":"u","createdAt":"2026-12-14T01:00:00Z","state":"OPEN","issueType":{"name":"Feature"},"labels":{"nodes":[{"name":"enhancement"},{"name":"priority: now"}]},"issueFieldValues":{"nodes":[]}}]}}}}"#;
        let issues = parse_issues(payload).unwrap();
        assert_eq!(issues[0].retired, ["enhancement", "priority: now"]);
        assert_eq!(issues[0].priority, None);
        assert_eq!(problems(&issues, &BTreeSet::new()).len(), 5); // no Priority, no Effort, two retired labels, no Consumer impact section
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
    fn plural_names_one_or_several() {
        assert_eq!(plural(0), "issues");
        assert_eq!(plural(1), "issue");
        assert_eq!(plural(2), "issues");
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

    #[test]
    fn the_page_issue_is_not_work_so_it_is_not_checked() {
        let mut page = issue(3, None, None, "2026-01-01");
        page.kind = None;
        page.page = Some("<!-- pantheon-scaffold:backlog -->".to_owned());
        assert!(problems(&[page], &BTreeSet::new()).is_empty());
    }
}
