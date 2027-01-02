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
//! `check` also prints, without failing, the open issues the page lists as possibly shipped, so a person can close them.
//! Issues of type `Dashboard`, the issue that holds the published page (its body starts with
//! `scaffold_core::backlog::MARKER`) and Renovate's pinned Dependency Dashboard are not work, so they are not checked.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use scaffold_core::backlog::{
    ACCEPTANCE, BacklogError, EFFORTS, Gate, IMPACT, Issue, NOT_DOING as MARKER, PRIORITIES,
    SATISFACTION, SUPERSEDED, Section, load, render_page, section, shipped_reason,
};

use crate::not_doing;

/// The issue types the account defines. The first three exist in every account; the last four are this account's, and
/// `Dashboard` is set by no form.
pub const TYPES: [&str; 7] = [
    "Bug",
    "Feature",
    "Task",
    "Spike",
    "Documentation",
    "Question",
    "Dashboard",
];
/// The types that describe a change, and so must say whether it reaches consumers, what its acceptance criteria are and
/// what its conditions of satisfaction are. A spike, a question or a documentation fix produces evidence or prose, not a
/// change to what renders; a spike's questions are its done condition.
pub const IMPACT_TYPES: [&str; 3] = ["Bug", "Feature", "Task"];

/// A refusal with nothing recorded is the state this check exists to make visible.
fn is_refusal(issue: &Issue) -> bool {
    !issue.is_open() && issue.state_reason.as_deref() == Some("NOT_PLANNED")
}

/// Reads the issues from a saved payload, or from `gh` when there is none.
fn read(root: &Path, source: Option<&str>) -> Result<Vec<Issue>, BacklogError> {
    match source {
        Some(file) => load(root, file),
        None => {
            let (owner, name) = scaffold_core::backlog::repository(root, "gh")?;
            scaffold_core::backlog::from_gh(root, "gh", &owner, &name)
        }
    }
}

/// What the release backlog command asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Render,
    Check,
}

/// `render` prints the order, `check` reports what is unrated. Under a readiness `gate`, `render` ranks only ready issues and `check`
/// also reports a value of the field the gate does not know.
pub(crate) fn command(
    action: Action,
    source: Option<&str>,
    gate: &Gate,
    root: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let issues = match read(root, source) {
        Ok(issues) => issues,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            return 1;
        }
    };
    if let Some(warning) = gate.unseen(&issues) {
        let _ = writeln!(err, "{warning}");
    }
    match action {
        Action::Render => match render_page(&issues, gate) {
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
            let shipped = possibly_shipped(&issues, gate);
            for line in &shipped {
                let _ = writeln!(out, "{line}");
            }
            if !shipped.is_empty() {
                let _ = writeln!(
                    out,
                    "{} possibly shipped; close each, or open the pull request that finishes it (nothing fails on this)",
                    shipped.len()
                );
            }
            let mut problems = problems(&issues, &entries);
            problems.extend(unknown_readiness(&issues, gate));
            if problems.is_empty() {
                let open = issues
                    .iter()
                    .filter(|issue| issue.is_open() && !issue.is_non_work())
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

/// One line per open work issue the page lists under "Possibly shipped", with the reason, for a person to close: it
/// is information, never a failure.
fn possibly_shipped(issues: &[Issue], gate: &Gate) -> Vec<String> {
    issues
        .iter()
        .filter(|issue| {
            issue.is_open() && !issue.is_non_work() && section(issue, gate) == Section::Shipped
        })
        .map(|issue| format!("#{} looks shipped: {}", issue.number, shipped_reason(issue)))
        .collect()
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
        if !issue.is_open() || issue.is_non_work() {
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
        let work = issue
            .kind
            .as_deref()
            .is_some_and(|kind| IMPACT_TYPES.contains(&kind));
        if work && !issue.impact {
            problems.push(format!(
                "#{}: no `## {IMPACT}` section, so whether it reaches consumer repositories is unanswered (write `None: <reason>` when it does not; .agents/rules/consumer-impact.md)",
                issue.number
            ));
        }
        if work && !issue.acceptance {
            problems.push(format!(
                "#{}: no `## {ACCEPTANCE}` checkbox list, so when it can be closed is undefined (write at least one `- [ ]` item; docs/issues.md)",
                issue.number
            ));
        }
        if work && !issue.satisfaction {
            problems.push(format!(
                "#{}: no `## {SATISFACTION}` answer, so the observable outcome is undefined (write one sentence; docs/issues.md)",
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

/// One line per open work issue whose gated field holds a value the gate does not know, so a renamed option is reported
/// rather than silently left unranked.
fn unknown_readiness(issues: &[Issue], gate: &Gate) -> Vec<String> {
    issues
        .iter()
        .filter(|issue| issue.is_open() && !issue.is_non_work())
        .filter_map(|issue| Some(format!("#{}: {}", issue.number, gate.unknown(issue)?)))
        .collect()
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
            acceptance: true,
            satisfaction: true,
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
    fn an_open_work_issue_missing_a_definition_of_done_section_is_reported() {
        let mut without_acceptance = issue(20, Some("Low"), Some("Low"), "2026-01-01");
        without_acceptance.acceptance = false;
        let mut without_satisfaction = issue(21, Some("Low"), Some("Low"), "2026-01-01");
        without_satisfaction.satisfaction = false;
        let problems = problems(
            &[without_acceptance, without_satisfaction],
            &BTreeSet::new(),
        );
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(
            problems[0].starts_with("#20: no `## Acceptance criteria` checkbox list"),
            "{problems:?}"
        );
        assert!(
            problems[1].starts_with("#21: no `## Conditions of satisfaction` answer"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_spike_documentation_question_closed_or_page_issue_is_exempt_from_the_definition_of_done() {
        let mut issues = Vec::new();
        for (number, kind) in [(30, "Spike"), (31, "Documentation"), (32, "Question")] {
            let mut exempt = issue(number, Some("Low"), Some("Low"), "2026-01-01");
            exempt.kind = Some(kind.to_owned());
            exempt.impact = false;
            exempt.acceptance = false;
            exempt.satisfaction = false;
            issues.push(exempt);
        }
        let mut closed = issue(33, Some("Low"), Some("Low"), "2026-01-01");
        closed.state = "CLOSED".to_owned();
        closed.impact = false;
        closed.acceptance = false;
        closed.satisfaction = false;
        issues.push(closed);
        let mut page = issue(34, Some("Low"), Some("Low"), "2026-01-01");
        page.page = Some(format!("{MARKER}\n# Backlog"));
        page.impact = false;
        page.acceptance = false;
        page.satisfaction = false;
        issues.push(page);
        let problems = problems(&issues, &BTreeSet::new());
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn a_retired_label_is_reported_not_ignored() {
        let payload = r#"{"data":{"repository":{"issues":{"nodes":[{"number":6,"title":"t","url":"u","createdAt":"2026-12-14T01:00:00Z","state":"OPEN","issueType":{"name":"Feature"},"labels":{"nodes":[{"name":"enhancement"},{"name":"priority: now"}]},"issueFieldValues":{"nodes":[]}}]}}}}"#;
        let issues = parse_issues(payload).unwrap();
        assert_eq!(issues[0].retired, ["enhancement", "priority: now"]);
        assert_eq!(issues[0].priority, None);
        assert_eq!(problems(&issues, &BTreeSet::new()).len(), 7); // no Priority, no Effort, two retired labels, no Consumer impact, Acceptance criteria or Conditions of satisfaction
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
    fn the_page_issue_is_not_work_so_it_is_not_checked() {
        let mut page = issue(3, None, None, "2026-01-01");
        page.kind = None;
        page.page = Some("<!-- pantheon-scaffold:backlog -->".to_owned());
        assert!(problems(&[page], &BTreeSet::new()).is_empty());
    }

    #[test]
    fn a_dashboard_typed_issue_is_not_work_even_when_unrated_and_without_the_body_sections() {
        let mut dashboard = issue(450, None, None, "2026-12-15");
        dashboard.kind = Some(scaffold_core::backlog::DASHBOARD_TYPE.to_owned());
        dashboard.impact = false;
        dashboard.acceptance = false;
        dashboard.satisfaction = false;
        assert!(dashboard.is_non_work());
        assert!(problems(&[dashboard], &BTreeSet::new()).is_empty());
    }

    #[test]
    fn the_dependency_dashboard_is_not_work_but_a_pinned_issue_is() {
        let mut dashboard = issue(436, None, None, "2026-12-15");
        dashboard.title = "Dependency Dashboard".to_owned();
        dashboard.dashboard = true;
        let mut pinned = issue(437, None, None, "2026-12-15");
        pinned.pinned = true;
        let problems = problems(&[dashboard, pinned], &BTreeSet::new());
        assert!(
            problems.iter().all(|problem| !problem.starts_with("#436:")),
            "{problems:?}"
        );
        assert!(
            problems.iter().any(|problem| problem.starts_with("#437:")),
            "{problems:?}"
        );
    }

    fn shipped_task(number: u64) -> Issue {
        let mut task = issue(number, Some("Low"), Some("Low"), "2026-01-01");
        task.merged_refs = vec![60];
        task
    }

    #[test]
    fn possibly_shipped_names_each_issue_and_its_reason() {
        let mut feature = issue(6, Some("Low"), Some("Low"), "2026-01-01");
        feature.kind = Some("Feature".to_owned());
        feature.sub_issues = 2;
        let mut claimed = shipped_task(7);
        claimed.pull_requests = vec![70];
        let mut closed = shipped_task(8);
        closed.state = "CLOSED".to_owned();
        let lines = possibly_shipped(
            &[
                shipped_task(5),
                feature,
                claimed,
                closed,
                issue(9, Some("Low"), Some("Low"), "2026-01-01"),
            ],
            &Gate::Off,
        );
        assert_eq!(
            lines,
            [
                "#5 looks shipped: merged #60",
                "#6 looks shipped: all 2 sub-issues closed"
            ]
        );
    }

    fn check(payload: &str) -> (i32, String, String) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("issues.json"), payload).unwrap();
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = command(
            Action::Check,
            Some("issues.json"),
            &Gate::Off,
            dir.path(),
            &mut out,
            &mut err,
        );
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    const SHIPPED_NODE: &str = r###"{"number":5,"title":"t","url":"u","createdAt":"2026-12-14T01:00:00Z","state":"OPEN","issueType":{"name":"Task"},"body":"## Consumer impact\nNone: docs.\n## Acceptance criteria\n- [x] done\n## Conditions of satisfaction\nIt works.","labels":{"nodes":[]},"issueFieldValues":{"nodes":[{"field":{"name":"Priority"},"value":"Low"},{"field":{"name":"Effort"},"value":"Low"}]}}"###;

    #[test]
    fn an_unknown_readiness_value_counts_only_on_open_work() {
        let gate = Gate::from(Some("Readiness".to_owned()));
        let mut open = issue(1, Some("Low"), Some("Low"), "2026-01-01");
        open.selects
            .insert("Readiness".to_owned(), "Maybe".to_owned());
        let mut closed = open.clone();
        closed.number = 2;
        closed.state = "CLOSED".to_owned();
        let mut dashboard = open.clone();
        dashboard.number = 3;
        dashboard.kind = Some(scaffold_core::backlog::DASHBOARD_TYPE.to_owned());
        assert_eq!(
            unknown_readiness(&[open, closed, dashboard], &gate),
            ["#1: Readiness \"Maybe\" is not Backlog or Ready"]
        );
    }

    #[test]
    fn a_gated_check_reports_a_readiness_value_it_does_not_know_and_render_ranks_only_ready() {
        let unknown = SHIPPED_NODE
            .replace(r#""number":5"#, r#""number":4"#)
            .replace("- [x] done", "- [ ] todo")
            .replace(
                r#"{"field":{"name":"Effort"},"value":"Low"}"#,
                r#"{"field":{"name":"Effort"},"value":"Low"},{"field":{"name":"Readiness"},"value":"Maybe"}"#,
            );
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("issues.json"), format!("[{unknown}]")).unwrap();
        let gate = Gate::from(Some("Readiness".to_owned()));
        let run = |action, gate: &Gate| {
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = command(
                action,
                Some("issues.json"),
                gate,
                dir.path(),
                &mut out,
                &mut err,
            );
            (
                code,
                String::from_utf8(out).unwrap(),
                String::from_utf8(err).unwrap(),
            )
        };
        let (code, _, err) = run(Action::Check, &gate);
        assert_eq!(code, 1);
        assert!(
            err.contains("#4: Readiness \"Maybe\" is not Backlog or Ready"),
            "{err}"
        );
        let (code, _, err) = run(Action::Check, &Gate::Off);
        assert_eq!((code, err.as_str()), (0, ""));
        let (code, out, _) = run(Action::Render, &gate);
        assert_eq!(code, 0);
        assert!(out.contains("## Needs review (1)"), "{out}");
    }

    #[test]
    fn a_status_gated_check_reports_a_category_key_it_does_not_know() {
        let parked = SHIPPED_NODE
            .replace(r#""number":5"#, r#""number":4"#)
            .replace("- [x] done", "- [ ] todo")
            .replacen(
                '{',
                r#"{"status":{"name":"Parked","category":{"key":"parked"}},"#,
                1,
            );
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("issues.json"), format!("[{parked}]")).unwrap();
        let run = |action, gate: &Gate| {
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = command(
                action,
                Some("issues.json"),
                gate,
                dir.path(),
                &mut out,
                &mut err,
            );
            (
                code,
                String::from_utf8(out).unwrap(),
                String::from_utf8(err).unwrap(),
            )
        };
        let (code, _, err) = run(Action::Check, &Gate::Status);
        assert_eq!(code, 1);
        assert!(
            err.contains(
                "#4: Status \"Parked\" has the category key \"parked\", which the gate does not know"
            ),
            "{err}"
        );
        let (code, out, _) = run(Action::Render, &Gate::Status);
        assert_eq!(code, 0);
        assert!(out.contains("## Needs review (1)"), "{out}");
    }

    #[test]
    fn check_prints_possibly_shipped_issues_and_still_passes() {
        let (code, out, err) = check(&format!("[{SHIPPED_NODE}]"));
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(
            out.contains("#5 looks shipped: every acceptance box ticked"),
            "{out}"
        );
        assert!(out.contains("1 possibly shipped"), "{out}");
    }

    #[test]
    fn check_prints_possibly_shipped_issues_beside_its_problems_and_keeps_failing() {
        let unrated = SHIPPED_NODE
            .replace(r#""number":5"#, r#""number":4"#)
            .replace(
                r#"{"field":{"name":"Effort"},"value":"Low"}"#,
                r#"{"field":{"name":"Other"},"value":"x"}"#,
            );
        let (code, out, err) = check(&format!("[{SHIPPED_NODE},{unrated}]"));
        assert_eq!(code, 1);
        assert!(err.contains("#4: no Effort field"), "{err}");
        assert!(out.contains("#5 looks shipped"), "{out}");
    }

    #[test]
    fn check_prints_no_shipped_line_when_none_looks_shipped() {
        let open = SHIPPED_NODE.replace("- [x] done", "- [ ] done");
        let (code, out, _) = check(&format!("[{open}]"));
        assert_eq!(code, 0);
        assert!(!out.contains("shipped"), "{out}");
    }
}
