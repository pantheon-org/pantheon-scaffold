use super::page::{PILL_BASE, PILLS, pill, pill_file};
use super::*;
use serde_json::{Value, json};
use std::path::PathBuf;

fn issue(number: u64, priority: Option<&str>, effort: Option<&str>, opened: &str) -> Issue {
    Issue {
        id: format!("I_{number}"),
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

fn rated(number: u64) -> Issue {
    issue(number, Some("High"), Some("Low"), "2026-01-01")
}

fn headings(page: &str) -> Vec<&str> {
    page.lines()
        .filter(|line| line.starts_with("## "))
        .collect()
}

fn rows(page: &str) -> Vec<&str> {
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
fn the_page_starts_with_the_marker_that_finds_its_issue() {
    let page = render_page(&[rated(1)], &Gate::Off).unwrap();
    assert!(
        page.starts_with(&format!("{MARKER}\n# Backlog\n")),
        "{page}"
    );
}

#[test]
fn an_issue_missing_a_field_is_listed_first_and_once() {
    let mut untyped = rated(9);
    untyped.kind = None;
    let page = render_page(
        &[
            rated(1),
            issue(7, None, Some("Low"), "2026-01-01"),
            issue(8, Some("Urgent"), None, "2026-01-01"),
            untyped,
        ],
        &Gate::Off,
    )
    .unwrap();
    assert_eq!(headings(&page), ["## Missing a field (3)", "## High (1)"]);
    assert!(page.contains("4 open: 3 missing a field"), "{page}");
    assert!(
        page.contains(&format!(
            "| [#8](https://example.com/8) | {} | Urgent | — |",
            pill("type", Some("Task"))
        )),
        "{page}"
    );
    assert!(
        page.contains(&format!(
            "| [#9](https://example.com/9) | — | High | {} |",
            pill("effort", Some("Low"))
        )),
        "{page}"
    );
    assert_eq!(rows(&page).len(), 4);
}

#[test]
fn each_open_issue_sits_in_the_first_section_that_applies() {
    let mut human = rated(2);
    human.needs_human = true;
    human.blocked_by = vec![1];
    let mut blocked = rated(3);
    blocked.blocked_by = vec![1, 2];
    blocked.pull_requests = vec![50];
    let mut progress = rated(4);
    progress.pull_requests = vec![51];
    let page = render_page(&[rated(1), human, blocked, progress], &Gate::Off).unwrap();
    assert_eq!(
        headings(&page),
        [
            "## Needs a person (1)",
            "## High (1)",
            "## Blocked (1)",
            "## In progress (1)"
        ]
    );
    assert!(
        page.contains(&format!(
            "| [#3](https://example.com/3) | #1, #2 | High | {} |",
            pill("effort", Some("Low"))
        )),
        "{page}"
    );
    assert!(
        page.contains(&format!(
            "| [#4](https://example.com/4) | #51 | High | {} |",
            pill("effort", Some("Low"))
        )),
        "{page}"
    );
    assert!(
        page.contains(&format!("Labelled `{HUMAN_LABEL}`")),
        "{page}"
    );
    assert!(
        page.contains(
            "4 open: 0 missing a field, 1 waiting on a person, 1 blocked, 1 in progress, 0 possibly shipped."
        ),
        "{page}"
    );
    assert_eq!(rows(&page).len(), 4);
}

const DASHBOARD_BODY: &str = "This issue lists Renovate updates and detected dependencies. Read the [Dependency Dashboard](https://docs.renovatebot.com/key-concepts/dashboard/) docs to learn more.";
const DASHBOARD_SIGNATURE_ONLY: &str =
    "This issue lists Renovate updates and detected dependencies. Read the docs to learn more.";
const DASHBOARD_DOCS_ONLY: &str = "Read the [Dependency Dashboard](https://docs.renovatebot.com/key-concepts/dashboard/) docs to learn more.";

#[test]
fn renovates_dependency_dashboard_is_non_work_but_a_lookalike_is_work() {
    let payload = json!([
        {"number": 436, "title": "Dependency Dashboard", "body": DASHBOARD_BODY, "state": "OPEN"},
        {"number": 437, "title": "Dependency Dashboard", "body": "An ordinary work issue.", "state": "OPEN"},
        {"number": 438, "title": "Not the dashboard", "body": DASHBOARD_BODY, "state": "OPEN"},
        {"number": 439, "title": "Dependency Dashboard", "body": DASHBOARD_SIGNATURE_ONLY, "state": "OPEN"},
        {"number": 440, "title": "Dependency Dashboard", "body": DASHBOARD_DOCS_ONLY, "state": "OPEN"}
    ])
    .to_string();
    let issues = parse_issues(&payload).unwrap();
    assert!(issues[0].dashboard);
    assert!(issues[0].is_non_work());
    assert!(!issues[1].dashboard);
    assert!(!issues[2].dashboard);
    assert!(
        issues[3].dashboard,
        "the Renovate signature alone identifies it"
    );
    assert!(
        issues[4].dashboard,
        "Renovate's docs link alone identifies it"
    );
}

#[test]
fn an_issue_of_type_dashboard_is_non_work_whatever_its_title_and_body() {
    let payload = json!([
        {"number": 450, "title": "Release notes", "body": "## Gap\n\nAn ordinary body.", "state": "OPEN", "issueType": {"name": DASHBOARD_TYPE}},
        {"number": 451, "title": "Backlog", "body": format!("{MARKER}\nold"), "state": "OPEN"}
    ])
    .to_string();
    let issues = parse_issues(&payload).unwrap();
    assert_eq!(issues[0].kind.as_deref(), Some(DASHBOARD_TYPE));
    assert!(
        issues[0].is_non_work(),
        "the Dashboard type is enough; the title and body need not look like a dashboard"
    );
    assert!(issues[1].is_non_work());
}

#[test]
fn a_dashboard_typed_issue_is_left_off_the_page_and_count() {
    let mut dashboard = issue(600, None, None, "2026-01-01");
    dashboard.kind = Some(DASHBOARD_TYPE.to_owned());
    let page = render_page(&[rated(1), dashboard], &Gate::Off).unwrap();
    assert!(!page.contains("issues/600"), "{page}");
    assert!(page.contains("1 open:"), "{page}");
}

#[test]
fn the_dependency_dashboard_is_left_off_the_page_but_a_pinned_work_issue_is_not() {
    let mut dashboard = issue(436, None, None, "2026-12-15");
    dashboard.title = "Dependency Dashboard".to_owned();
    dashboard.dashboard = true;
    let mut pinned_unrated = issue(437, None, Some("Low"), "2026-12-15");
    pinned_unrated.pinned = true;
    let page = render_page(&[rated(1), dashboard, pinned_unrated], &Gate::Off).unwrap();
    assert!(!page.contains("issues/436"), "{page}");
    assert!(page.contains("## Missing a field (1)"), "{page}");
    assert!(page.contains("[#437](https://example.com/437)"), "{page}");
    assert!(page.contains("2 open: 1 missing a field"), "{page}");
}

#[test]
fn closed_issues_and_the_page_issue_are_left_off_the_page() {
    let mut closed = rated(2);
    closed.state = "CLOSED".to_owned();
    let mut holder = issue(3, None, None, "2026-01-01");
    holder.page = Some(format!("{MARKER}\nold"));
    let page = render_page(&[rated(1), closed, holder], &Gate::Off).unwrap();
    assert!(page.contains("1 open:"), "{page}");
    assert_eq!(rows(&page).len(), 1);
    assert!(
        !headings(&page).contains(&"## Missing a field (1)"),
        "{page}"
    );
}

#[test]
fn a_title_is_one_table_cell() {
    let mut with_pipe = rated(9);
    with_pipe.title = "a | b\nc".to_owned();
    let page = render_page(&[with_pipe], &Gate::Off).unwrap();
    assert!(page.contains("| a \\| b c |"), "{page}");
}

#[test]
fn the_page_is_the_same_every_render_and_ends_in_one_newline() {
    let issues = vec![issue(2, Some("High"), Some("High"), "2026-02-01"), rated(1)];
    let first = render_page(&issues, &Gate::Off).unwrap();
    assert_eq!(first, render_page(&issues, &Gate::Off).unwrap());
    assert!(first.ends_with("|\n"), "{first:?}");
}

#[test]
fn an_empty_tracker_is_a_page_with_no_sections() {
    let page = render_page(&[], &Gate::Off).unwrap();
    assert!(headings(&page).is_empty(), "{page}");
    assert!(page.contains("0 open:"), "{page}");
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
    assert!(!has_impact("## Consumer impact\n\n---\n"));
    assert!(!has_impact("## Consumer impact\n\n_Generated by a tool_\n"));
    assert!(!has_impact("We should think about consumer impact."));
    assert_eq!(section_lines("no heading", IMPACT), None);
    assert_eq!(
        section_lines("## Consumer impact\n\nanswer\n", IMPACT),
        Some(vec!["", "answer"])
    );
}

#[test]
fn an_acceptance_section_needs_a_checkbox_item() {
    assert!(has_acceptance(
        "## Gap\n\nx\n\n## Acceptance criteria\n\n- [ ] The check fails\n"
    ));
    assert!(has_acceptance(
        "### acceptance criteria\n- [x] A test covers it\n"
    ));
    assert!(!has_acceptance("## Gap\n\nx\n"));
    assert!(!has_acceptance(
        "## Acceptance criteria\n\nThe check should fail.\n"
    ));
    assert!(!has_acceptance(
        "## Acceptance criteria\n\nprose\n## Evidence\n\n- [ ] not under the heading\n"
    ));
    assert!(!has_acceptance(
        "We should think about acceptance criteria."
    ));
}

/// With `options.bdd` the issue forms ask for each criterion as a Given/When/Then scenario written as a checkbox item (#663), so an
/// issue filed that way still has acceptance criteria. Bare scenarios, with no checkbox, do not count.
#[test]
fn given_when_then_checkbox_items_are_acceptance_criteria() {
    assert!(has_acceptance(
        "## Acceptance criteria\n\n- [ ] Given a repository with no release tag When migrate runs Then it seeds 0.0.0\n"
    ));
    assert!(!has_acceptance(
        "## Acceptance criteria\n\nGiven a repository with no release tag\nWhen migrate runs\nThen it seeds 0.0.0\n"
    ));
}

#[test]
fn a_conditions_of_satisfaction_section_needs_an_answer() {
    assert!(has_satisfaction(
        "## Gap\n\nx\n\n## Conditions of satisfaction\n\nThe outcome is observable.\n"
    ));
    assert!(has_satisfaction(
        "### conditions of satisfaction\n- Sentence one.\n"
    ));
    assert!(!has_satisfaction("## Gap\n\nx\n"));
    assert!(!has_satisfaction(
        "## Conditions of satisfaction\n\n## Evidence\n\ny\n"
    ));
    assert!(!has_satisfaction(
        "## Conditions of satisfaction\n\n---\n_Generated by a tool_\n"
    ));
    assert!(!has_satisfaction("## Conditions of satisfaction\n\n---\n"));
    assert!(!has_satisfaction(
        "## Conditions of satisfaction\n\n_Generated by a tool_\n"
    ));
    assert!(!has_satisfaction(
        "We should think about conditions of satisfaction."
    ));
}

#[test]
fn the_two_new_sections_are_read_from_the_payload() {
    let payload = r###"[{"number":7,"body":"## Acceptance criteria\n- [ ] one\n\n## Conditions of satisfaction\nThe outcome is visible."}]"###;
    let issues = parse_issues(payload).unwrap();
    assert!(issues[0].acceptance);
    assert!(issues[0].satisfaction);
    let payload = r###"[{"number":8,"body":"## Acceptance criteria\nprose\n\n## Conditions of satisfaction\n---"}]"###;
    let issues = parse_issues(payload).unwrap();
    assert!(!issues[0].acceptance);
    assert!(!issues[0].satisfaction);
}

#[test]
fn a_marker_line_gives_its_value_without_backticks() {
    assert_eq!(
        marker("Closed.\nNot-doing: `no-codeql`\n", NOT_DOING).as_deref(),
        Some("no-codeql")
    );
    assert_eq!(marker("Not-doing:   \n", NOT_DOING), None);
    assert_eq!(marker("nothing", SUPERSEDED), None);
}

const FULL: &str = r###"{"data":{"repository":{"issues":{"nodes":[{"id":"I_kw","number":319,"title":"feat(triage): rate issues","url":"https://github.com/o/r/issues/319","createdAt":"2026-12-14T09:12:00Z","state":"OPEN","isPinned":false,"issueType":{"name":"Task"},"body":"## Consumer impact\n\nNone: docs.","labels":{"nodes":[{"name":"enhancement"},{"name":"needs-human"}]},"blockedBy":{"nodes":[{"number":12,"state":"OPEN"},{"number":13,"state":"CLOSED"}]},"closedByPullRequestsReferences":{"nodes":[{"number":400,"state":"OPEN"},{"number":401,"state":"MERGED"}]},"issueFieldValues":{"nodes":[{"__typename":"IssueFieldSingleSelectValue","field":{"name":"Priority"},"value":"Urgent"},{"__typename":"IssueFieldSingleSelectValue","field":{"name":"Effort"},"value":"Medium"}]}}]}}}}"###;

#[test]
fn every_fact_is_read_from_the_payload() {
    let issues = parse_issues(FULL).unwrap();
    assert_eq!(
        issues,
        [Issue {
            id: "I_kw".to_owned(),
            number: 319,
            title: "feat(triage): rate issues".to_owned(),
            url: "https://github.com/o/r/issues/319".to_owned(),
            opened: "2026-12-14".to_owned(),
            kind: Some("Task".to_owned()),
            priority: Some("Urgent".to_owned()),
            effort: Some("Medium".to_owned()),
            retired: vec!["enhancement".to_owned()],
            state: "OPEN".to_owned(),
            impact: true,
            needs_human: true,
            blocked_by: vec![12],
            pull_requests: vec![400],
            ..Issue::default()
        }]
    );
}

#[test]
fn a_body_that_starts_with_the_marker_is_the_page() {
    let payload = format!(
        r#"[{{"number":1,"body":"{MARKER}\n# Backlog","isPinned":true}},{{"number":2,"body":"see {MARKER}"}}]"#
    );
    let issues = parse_issues(&payload).unwrap();
    assert_eq!(
        issues[0].page.as_deref(),
        Some(format!("{MARKER}\n# Backlog").as_str())
    );
    assert!(issues[0].pinned);
    assert_eq!(issues[1].page, None, "the marker must start the body");
}

#[test]
fn a_value_the_field_no_longer_offers_is_kept_and_reported() {
    let payload = r#"[{"number":7,"issueFieldValues":{"nodes":[{"field":{"name":"Priority"},"value":"Blocker"},{"field":{"name":"Effort"},"value":""}]}}]"#;
    let issues = parse_issues(payload).unwrap();
    assert_eq!(issues[0].priority.as_deref(), Some("Blocker"));
    assert_eq!(issues[0].effort, None, "an empty value is unset");
    assert_eq!(
        issues[0].unknown,
        ["Priority \"Blocker\" is not a value the field offers"]
    );
}

#[test]
fn a_page_names_the_cursor_of_the_next_one() {
    let payload = r#"{"data":{"repository":{"issues":{"pageInfo":{"hasNextPage":true,"endCursor":"CUR"},"nodes":[{"number":1}]}}}}"#;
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
            .to_string()
            .contains("data.repository.issues")
    );
    assert!(
        parse_issues("not json")
            .unwrap_err()
            .to_string()
            .contains("not JSON")
    );
    assert!(
        parse_issues(r#"[{"title":"no number"}]"#)
            .unwrap_err()
            .to_string()
            .contains("number")
    );
}

/// A stand-in for `gh`: it records the first words of every call in `calls`, the whole of the last body it was given in
/// `body`, and answers each call the way GitHub would. `pin-fails` makes the pin mutation fail; `types-fail`, `no-dashboard-type`,
/// `type-fails` and `type-dropped` shape the issue-types read and the type change, whose whole arguments go to `type-calls`.
struct FakeGh {
    dir: tempfile::TempDir,
    program: PathBuf,
}

impl FakeGh {
    fn new(issues: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("issues.json"), issues).unwrap();
        std::fs::write(
            dir.path().join("statuses.json"),
            r#"{"data":{"repository":{"planningStatuses":{"nodes":[{"id":"IS_D","name":"Draft","category":{"key":"backlog"}},{"id":"IS_B","name":"Backlog","category":{"key":"backlog"}},{"id":"IS_T","name":"Todo","category":{"key":"planned"}},{"id":"IS_P","name":"In progress","category":{"key":"started"}}]}}}}"#,
        )
        .unwrap();
        let program = dir.path().join("gh");
        let script = format!(
            r#"#!/bin/sh
d='{dir}'
printf '%s\n' "$1 $2 $3 $4" | head -n 1 | cut -c1-34 >> "$d/calls"
for a in "$@"; do case "$a" in body=*) printf '%s' "${{a#body=}}" > "$d/body";; esac; done
case "$1 $2" in
  "repo view") echo o/r ;;
  "api graphql")
    case "$*" in
      *planningStatuses*) cat "$d/statuses.json" ;;
      *setIssueStatus*)
        for a in "$@"; do case "$a" in issue=*|status=*) printf '%s ' "$a" >> "$d/status-calls";; esac; done
        echo >> "$d/status-calls"
        [ -e "$d/set-fails" ] && {{ echo 'status refused' >&2; exit 1; }}
        echo '{{}}' ;;
      *"refs("*) if [ -e "$d/branches.json" ]; then
        case "$*" in *after=*) cat "$d/next-branches.json" ;; *) cat "$d/branches.json" ;; esac
      else echo '{{"data":{{"repository":{{"refs":{{"pageInfo":{{"hasNextPage":false}},"nodes":[]}}}}}}}}'; fi ;;
      *pinIssue*) [ -e "$d/pin-fails" ] && {{ echo 'pin refused' >&2; exit 1; }}; echo '{{}}' ;;
      *timelineItems*) if [ -e "$d/shipped.json" ]; then cat "$d/shipped.json"
      else echo '{{"data":{{"repository":{{"issues":{{"pageInfo":{{"hasNextPage":false}},"nodes":[]}}}}}}}}'; fi ;;
      *after=*) cat "$d/next.json" ;;
      *) cat "$d/issues.json" ;;
    esac ;;
  "api repos/o/r/issue-types")
    [ -e "$d/types-fail" ] && {{ echo 'types refused' >&2; exit 1; }}
    if [ -e "$d/no-dashboard-type" ]; then printf 'Bug\nTask\n'; else printf 'Bug\nDashboard\nTask\n'; fi ;;
  "api -X")
    case "$*" in
      *type=*)
        printf '%s\n' "$*" >> "$d/type-calls"
        [ -e "$d/type-fails" ] && {{ echo 'type refused' >&2; exit 1; }}
        [ -e "$d/type-dropped" ] && {{ echo; exit 0; }}
        echo Dashboard; exit 0 ;;
    esac
    case "$3" in
      PATCH) echo 5 ;;
      POST) printf '42\nNODE42\n' ;;
    esac ;;
  *) echo "unexpected: $*" >&2; exit 9 ;;
esac
"#,
            dir = dir.path().display()
        );
        std::fs::write(&program, script).unwrap();
        crate::testutil::settle(&program);
        Self { dir, program }
    }

    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.path().join("calls"))
            .unwrap_or_default()
            .lines()
            .map(|line| line.trim_end().to_owned())
            .collect()
    }

    fn body(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("body")).unwrap_or_default()
    }

    /// The `issue=` and `status=` arguments of every `setIssueStatus` call, one call per line.
    fn status_calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.path().join("status-calls"))
            .unwrap_or_default()
            .lines()
            .map(|line| line.trim_end().to_owned())
            .collect()
    }

    /// Writes `name` in the fake's folder, as a payload it answers with or a switch that makes a call fail.
    fn put(&self, name: &str, contents: &str) {
        std::fs::write(self.dir.path().join(name), contents).unwrap();
    }

    fn migrate(&self, field: &str, apply: bool) -> (i32, String, String) {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = migrate::run(
            &migrate::Migration { field, apply },
            self.dir.path(),
            &self.program.display().to_string(),
            &mut out,
            &mut err,
        );
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn run(&self, args: &[&str]) -> (i32, String, String) {
        let mut words = args.iter();
        let action = match words.next() {
            Some(&"render") => Action::Render,
            Some(&"publish") => Action::Publish,
            other => panic!("test helper only accepts render or publish, got {other:?}"),
        };
        let mut issues = None;
        let mut dry_run = false;
        let mut readiness = None;
        let mut gate = None;
        while let Some(word) = words.next() {
            match *word {
                "--issues" => issues = Some(*words.next().expect("the test passes an issue file")),
                "--dry-run" => dry_run = true,
                "--readiness" => {
                    readiness = Some((*words.next().expect("the test names a field")).to_owned());
                }
                "--gate" => {
                    gate = Some(
                        words
                            .next()
                            .expect("the test names a gate")
                            .parse::<GateName>()
                            .expect("the test names a known gate"),
                    );
                }
                other => panic!("test helper does not understand {other:?}"),
            }
        }
        let mut out = Vec::new();
        let mut err = Vec::new();
        let request = Request {
            action,
            source: issues,
            dry_run,
            gate: Gate::choose(gate, readiness).expect("the test gives one gate"),
        };
        let code = command(
            &request,
            self.dir.path(),
            &self.program.display().to_string(),
            &mut out,
            &mut err,
        );
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }
}

fn node(number: u64, body: &str, pinned: bool) -> Value {
    json!({
        "id": format!("I_{number}"), "number": number, "title": format!("issue {number}"),
        "url": format!("https://example.com/{number}"), "createdAt": "2026-12-14T01:00:00Z", "state": "OPEN",
        "isPinned": pinned, "issueType": {"name": "Task"}, "body": body,
        "issueFieldValues": {"nodes": [
            {"field": {"name": "Priority"}, "value": "High"}, {"field": {"name": "Effort"}, "value": "Low"}
        ]},
    })
}

fn payload(nodes: &[Value]) -> String {
    json!({"data": {"repository": {"issues": {"pageInfo": {"hasNextPage": false}, "nodes": nodes}}}}).to_string()
}

#[test]
fn render_prints_the_page_read_from_gh_and_writes_nothing() {
    let gh = FakeGh::new(&payload(&[node(1, "work", false)]));
    let (code, out, err) = gh.run(&["render"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.starts_with(MARKER), "{out}");
    assert!(out.contains("## High (1)"), "{out}");
    assert_eq!(
        gh.calls(),
        [
            "repo view --json nameWithOwner",
            "api graphql -f query=query($owner:",
            "api graphql -f query=query($owner:",
            "api graphql -f query=query($owner:"
        ]
    );
}

#[test]
fn publish_creates_and_pins_the_page_issue_when_there_is_none() {
    let gh = FakeGh::new(&payload(&[node(1, "work", false)]));
    let (code, out, err) = gh.run(&["publish"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, "created the backlog issue #42\n");
    let calls = gh.calls();
    assert_eq!(calls[4], "api -X POST repos/o/r/issues");
    assert!(
        calls[5].starts_with("api graphql -f query=mutation"),
        "{calls:?}"
    );
    assert!(gh.body().starts_with(MARKER), "{}", gh.body());
    assert!(
        gh.body().contains("[#1](https://example.com/1)"),
        "{}",
        gh.body()
    );
}

#[test]
fn publish_leaves_the_dependency_dashboard_off_the_page() {
    let dashboard = json!({
        "id": "I_436", "number": 436, "title": "Dependency Dashboard",
        "url": "https://example.com/436", "createdAt": "2026-12-15T01:00:00Z", "state": "OPEN",
        "isPinned": true, "body": DASHBOARD_BODY
    });
    let gh = FakeGh::new(&payload(&[node(1, "work", false), dashboard]));
    let (code, out, err) = gh.run(&["publish"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.starts_with("created the backlog issue #42"), "{out}");
    assert!(
        gh.body().contains("[#1](https://example.com/1)"),
        "{}",
        gh.body()
    );
    assert!(!gh.body().contains("issues/436"), "{}", gh.body());
}

#[test]
fn publish_edits_the_page_issue_when_the_order_changed() {
    let gh = FakeGh::new(&payload(&[
        node(1, "work", false),
        node(5, &format!("{MARKER}\nan old page"), true),
    ]));
    let (code, out, err) = gh.run(&["publish"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, "updated the backlog in #5\n");
    assert_eq!(
        gh.calls().len(),
        5,
        "a pinned issue is not pinned again: {:?}",
        gh.calls()
    );
    assert_eq!(gh.calls()[4], "api -X PATCH repos/o/r/issues/5");
    assert!(
        !gh.body().contains("issues/5)"),
        "the page lists itself: {}",
        gh.body()
    );
}

#[test]
fn publish_writes_nothing_when_the_page_is_current() {
    let page = render_page(
        &parse_issues(&payload(&[node(1, "work", false)])).unwrap(),
        &Gate::Off,
    )
    .unwrap();
    let gh = FakeGh::new(&payload(&[node(1, "work", false), node(5, &page, true)]));
    let (code, out, err) = gh.run(&["publish"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, "#5 already shows the backlog; nothing written\n");
    assert_eq!(gh.calls().len(), 4, "{:?}", gh.calls());
}

#[test]
fn publish_pins_an_unpinned_page_issue_and_a_refused_pin_is_only_a_warning() {
    let gh = FakeGh::new(&payload(&[node(5, &format!("{MARKER}\nold"), false)]));
    std::fs::write(gh.dir.path().join("pin-fails"), "").unwrap();
    let (code, out, err) = gh.run(&["publish"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "updated the backlog in #5\n");
    assert!(
        err.starts_with("warning: the backlog page was written but not pinned (pin refused)"),
        "{err}"
    );
}

#[test]
fn the_oldest_page_issue_is_the_one_kept() {
    let gh = FakeGh::new(&payload(&[
        node(9, &format!("{MARKER}\nnewer"), true),
        node(5, &format!("{MARKER}\nolder"), true),
    ]));
    let (code, out, _) = gh.run(&["publish"]);
    assert_eq!(code, 0);
    assert_eq!(out, "updated the backlog in #5\n");
}

#[test]
fn a_dry_run_prints_the_page_and_says_what_it_would_do() {
    let gh = FakeGh::new(&payload(&[node(1, "work", false)]));
    let (code, out, err) = gh.run(&["publish", "--dry-run"]);
    assert_eq!(code, 0);
    assert!(out.starts_with(MARKER), "{out}");
    assert_eq!(err, "dry run: would create and pin a new issue\n");
    assert!(
        gh.calls().iter().all(|call| !call.contains("-X")),
        "{:?}",
        gh.calls()
    );
}

#[test]
fn a_page_too_long_for_an_issue_is_an_error_before_any_write() {
    let gh = FakeGh::new("[]");
    let mut err = Vec::new();
    let long = "x".repeat(MAX_BODY + 1);
    let error = publish(
        gh.dir.path(),
        &gh.program.display().to_string(),
        ("o", "r"),
        &[],
        &long,
        &mut err,
    )
    .unwrap_err();
    assert!(error.to_string().contains("65536"), "{error}");
    assert!(gh.calls().is_empty());
}

#[test]
fn a_gh_that_fails_is_an_error_carrying_its_stderr() {
    let gh = FakeGh::new("[]");
    std::fs::write(&gh.program, "#!/bin/sh\necho boom >&2\nexit 1\n").unwrap();
    crate::testutil::settle(&gh.program);
    let (code, _, err) = gh.run(&["render"]);
    assert_eq!(code, 1);
    assert!(err.starts_with("gh repo view: boom"), "{err}");
}

#[test]
fn render_reads_a_saved_payload_relative_to_the_root() {
    let gh = FakeGh::new("[]");
    std::fs::write(
        gh.dir.path().join("saved.json"),
        payload(&[node(1, "w", false)]),
    )
    .unwrap();
    let (code, out, _) = gh.run(&["render", "--issues", "saved.json"]);
    assert_eq!(code, 0);
    assert!(out.contains("## High (1)"), "{out}");
    assert!(gh.calls().is_empty(), "a saved payload needs no gh");
    let (code, _, err) = gh.run(&["render", "--issues", "missing.json"]);
    assert_eq!(code, 1);
    assert!(err.contains("missing.json"), "{err}");
}

#[test]
fn a_closed_issue_keeps_its_reason_and_the_record_it_names() {
    let payload = r#"[{"number":9,"state":"CLOSED","stateReason":"NOT_PLANNED","body":"No.\nNot-doing: `no-x`\nSuperseded-by: #12"},{"number":10,"labels":{"nodes":[{"name":"rust"}]}}]"#;
    let issues = parse_issues(payload).unwrap();
    assert!(!issues[0].is_open());
    assert_eq!(issues[0].state_reason.as_deref(), Some("NOT_PLANNED"));
    assert_eq!(issues[0].not_doing.as_deref(), Some("no-x"));
    assert_eq!(issues[0].successor.as_deref(), Some("#12"));
    assert!(
        issues[1].is_open(),
        "an issue with no state is read as open"
    );
    assert!(
        !issues[1].needs_human,
        "only the needs-human label marks it"
    );
}

#[test]
fn a_read_that_would_never_end_is_an_error() {
    let looping = r#"{"data":{"repository":{"issues":{"pageInfo":{"hasNextPage":true,"endCursor":"SAME"},"nodes":[{"number":1}]}}}}"#;
    let gh = FakeGh::new(looping);
    std::fs::write(gh.dir.path().join("next.json"), looping).unwrap();
    let (code, _, err) = gh.run(&["render"]);
    assert_eq!(code, 1);
    assert!(err.contains("more than 100 pages"), "{err}");
    assert_eq!(gh.calls().len(), 1 + MAX_PAGES);
}

#[test]
fn a_page_of_exactly_the_limit_is_written() {
    let gh = FakeGh::new("[]");
    let mut err = Vec::new();
    let page = "x".repeat(MAX_BODY);
    let outcome = publish(
        gh.dir.path(),
        &gh.program.display().to_string(),
        ("o", "r"),
        &[],
        &page,
        &mut err,
    )
    .unwrap();
    assert_eq!(outcome, Outcome::Created(42));
}

#[test]
fn a_dry_run_with_a_saved_payload_needs_no_gh_and_says_whether_the_page_would_change() {
    let current = render_page(
        &parse_issues(&payload(&[node(1, "work", false)])).unwrap(),
        &Gate::Off,
    )
    .unwrap();
    let gh = FakeGh::new("[]");
    std::fs::write(
        gh.dir.path().join("same.json"),
        payload(&[node(1, "work", false), node(5, &current, true)]),
    )
    .unwrap();
    std::fs::write(
        gh.dir.path().join("moved.json"),
        payload(&[
            node(1, "work", false),
            node(5, &format!("{MARKER}\nold"), true),
        ]),
    )
    .unwrap();

    let (code, _, err) = gh.run(&["publish", "--dry-run", "--issues", "same.json"]);
    assert_eq!(
        (code, err.as_str()),
        (0, "dry run: would leave #5 as it is\n")
    );
    let (code, _, err) = gh.run(&["publish", "--dry-run", "--issues", "moved.json"]);
    assert_eq!((code, err.as_str()), (0, "dry run: would update #5\n"));
    assert!(gh.calls().is_empty(), "{:?}", gh.calls());

    let (code, out, _) = gh.run(&["publish", "--issues", "moved.json"]);
    assert_eq!(code, 0);
    assert_eq!(out, "updated the backlog in #5\n");
    assert_eq!(
        gh.calls(),
        [
            "repo view --json nameWithOwner",
            "api -X PATCH repos/o/r/issues/5"
        ]
    );
}

#[test]
fn every_page_is_read_until_the_last() {
    let first = r#"{"data":{"repository":{"issues":{"pageInfo":{"hasNextPage":true,"endCursor":"C1"},"nodes":[{"number":1}]}}}}"#;
    let gh = FakeGh::new(first);
    std::fs::write(gh.dir.path().join("next.json"), r#"{"data":{"repository":{"issues":{"pageInfo":{"hasNextPage":false},"nodes":[{"number":2}]}}}}"#).unwrap();
    let issues = from_gh(gh.dir.path(), &gh.program.display().to_string(), "o", "r").unwrap();
    let numbers: Vec<u64> = issues.iter().map(|issue| issue.number).collect();
    assert_eq!(numbers, [1, 2]);
    assert_eq!(gh.calls().len(), 4);
}

#[test]
fn type_and_effort_are_pills_and_an_unset_or_retired_value_is_text() {
    assert_eq!(
        pill("effort", Some("Medium")),
        format!("![Medium]({PILL_BASE}/effort-medium.svg)")
    );
    assert_eq!(pill("type", None), "—");
    assert_eq!(pill("effort", Some("Blocker")), "Blocker");
    assert_eq!(
        pill("effort", Some("Bug")),
        "Bug",
        "a value is looked up on its own axis"
    );
    let page = render_page(&[rated(1)], &Gate::Off).unwrap();
    assert!(
        page.contains(&format!(
            "| ![Task]({PILL_BASE}/type-task.svg) | ![Low]({PILL_BASE}/effort-low.svg) |"
        )),
        "{page}"
    );
}

#[test]
fn every_pill_value_has_its_image_in_the_repository() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/assets/pills");
    let mut wanted = Vec::new();
    for (axis, values) in PILLS {
        for value in values {
            wanted.push(pill_file(axis, value).expect("a listed value has a file"));
        }
    }
    for file in &wanted {
        let svg = std::fs::read_to_string(dir.join(file))
            .unwrap_or_else(|e| panic!("{file} is missing: {e}"));
        let label = file.split_once('-').unwrap().1.trim_end_matches(".svg");
        assert!(
            svg.to_lowercase().contains(&format!(">{label}</text>")),
            "{file} does not say {label}"
        );
    }
    let mut on_disk: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    on_disk.sort();
    wanted.sort();
    assert_eq!(
        on_disk, wanted,
        "an image without a value, or a value without an image"
    );
}

fn dashboard(kind: Option<&str>, state: &str) -> Value {
    let mut node = json!({
        "id": "I_597", "number": 597, "title": "Dependency Dashboard",
        "url": "https://example.com/597", "createdAt": "2026-12-18T23:28:04Z", "state": state,
        "isPinned": false, "body": DASHBOARD_BODY
    });
    if let Some(kind) = kind {
        node["issueType"] = json!({ "name": kind });
    }
    node
}

impl FakeGh {
    fn flag(&self, name: &str) {
        std::fs::write(self.dir.path().join(name), "").unwrap();
    }

    fn type_calls(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("type-calls")).unwrap_or_default()
    }
}

#[test]
fn publish_sets_the_dashboard_type_on_an_open_renovate_dashboard_and_sends_only_the_type() {
    for kind in [None, Some("Task")] {
        let gh = FakeGh::new(&payload(&[node(1, "work", false), dashboard(kind, "OPEN")]));
        let (code, out, err) = gh.run(&["publish"]);
        assert_eq!((code, err.as_str()), (0, ""), "{kind:?}");
        assert!(out.starts_with("created the backlog issue #42"), "{out}");
        assert!(
            gh.calls()
                .iter()
                .any(|c| c.starts_with("api repos/o/r/issue-types")),
            "{:?}",
            gh.calls()
        );
        let calls = gh.type_calls();
        assert_eq!(calls.lines().count(), 1, "{calls}");
        assert!(
            calls.contains("PATCH repos/o/r/issues/597 -f type=Dashboard"),
            "{calls}"
        );
        assert!(!calls.contains("body="), "{calls}");
    }
}

#[test]
fn publish_leaves_a_typed_or_closed_dashboard_alone() {
    for node597 in [
        dashboard(Some("Dashboard"), "OPEN"),
        dashboard(None, "CLOSED"),
    ] {
        let gh = FakeGh::new(&payload(&[node(1, "work", false), node597]));
        let (code, _, err) = gh.run(&["publish"]);
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(
            gh.calls().iter().all(|c| !c.contains("issue-types")),
            "{:?}",
            gh.calls()
        );
        assert_eq!(gh.type_calls(), "");
    }
}

#[test]
fn publish_types_nothing_and_says_nothing_where_the_repository_has_no_dashboard_type() {
    let gh = FakeGh::new(&payload(&[node(1, "work", false), dashboard(None, "OPEN")]));
    gh.flag("no-dashboard-type");
    let (code, _, err) = gh.run(&["publish"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(gh.type_calls(), "");
}

#[test]
fn a_refused_dropped_or_unreadable_type_is_only_a_warning() {
    let cases = [
        (
            "type-fails",
            "warning: the type of #597 was not set (type refused)",
        ),
        (
            "type-dropped",
            "warning: GitHub did not set the type of #597",
        ),
        (
            "types-fail",
            "warning: the issue types could not be read (types refused)",
        ),
    ];
    for (flag, start) in cases {
        let gh = FakeGh::new(&payload(&[node(1, "work", false), dashboard(None, "OPEN")]));
        gh.flag(flag);
        let (code, out, err) = gh.run(&["publish"]);
        assert_eq!(code, 0, "{flag}: {err}");
        assert!(
            out.starts_with("created the backlog issue #42"),
            "{flag}: {out}"
        );
        assert!(err.starts_with(start), "{flag}: {err}");
    }
}

#[test]
fn a_dry_run_says_which_dashboard_it_would_type_and_writes_nothing() {
    let gh = FakeGh::new(&payload(&[node(1, "work", false), dashboard(None, "OPEN")]));
    let (code, _, err) = gh.run(&["publish", "--dry-run"]);
    assert_eq!(code, 0);
    assert_eq!(
        err,
        "dry run: would create and pin a new issue\ndry run: would set the type Dashboard on #597 where the repository has it\n"
    );
    assert_eq!(gh.type_calls(), "");
    assert!(
        gh.calls().iter().all(|c| !c.contains("-X")),
        "{:?}",
        gh.calls()
    );
}

const COMMIT_TYPES: &str = include_str!("../../../../.github/commit-types.txt");

#[test]
fn the_branch_types_are_the_commit_types() {
    let listed: Vec<&str> = COMMIT_TYPES
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    assert_eq!(listed, BRANCH_TYPES);
}

#[test]
fn a_branch_names_its_issue_only_in_the_convention() {
    assert_eq!(branch_issue("feat/545-list-branches"), Some(545));
    assert_eq!(branch_issue("fix/7-a.b_c"), Some(7));
    for ignored in [
        "main",
        "dependabot/cargo/serde-1",
        "renovate/serde-1.x",
        "release-please--branches--main",
        "claude/project-thread-yko6pv",
        "feat/545",
        "feat/545-",
        "feat/545--slug",
        "feat/-slug",
        "feat/x-545-slug",
        "wip/545-slug",
        "feat/545-slug/extra",
        "feat/99999999999999999999999-slug",
    ] {
        assert_eq!(branch_issue(ignored), None, "{ignored}");
    }
}

fn with_branches(payload: &str, branches: &[&str]) -> Vec<Issue> {
    let mut value: Value = serde_json::from_str(payload).unwrap();
    let nodes: Vec<Value> = branches
        .iter()
        .map(|name| json!({ "name": name }))
        .collect();
    value["data"]["repository"]["refs"] =
        json!({ "pageInfo": {"hasNextPage": false}, "nodes": nodes });
    parse_issues(&value.to_string()).unwrap()
}

#[test]
fn a_branch_moves_only_the_open_issue_it_names_into_progress() {
    let nodes = [
        node(545, "", false),
        node(546, "", false),
        node(7, "", false),
    ];
    let issues = with_branches(
        &payload(&nodes),
        &[
            "main",
            "feat/545-slug",
            "dependabot/x",
            "claude/project-thread-1",
            "fix/999-gone",
        ],
    );
    let branches: Vec<(u64, Vec<String>)> = issues
        .iter()
        .map(|i| (i.number, i.branches.clone()))
        .collect();
    assert_eq!(
        branches,
        [
            (545, vec!["feat/545-slug".to_owned()]),
            (546, vec![]),
            (7, vec![])
        ]
    );
    let page = render_page(&issues, &Gate::Off).unwrap();
    assert_eq!(
        headings(&page),
        ["## High (2)", "## In progress (1)"],
        "{page}"
    );
    assert!(page.contains("| `feat/545-slug` |"), "{page}");
    assert!(
        page.contains(
            "3 open: 0 missing a field, 0 waiting on a person, 0 blocked, 1 in progress, 0 possibly shipped."
        ),
        "{page}"
    );
}

#[test]
fn an_issue_with_a_branch_and_a_pull_request_is_listed_once_with_both() {
    let mut both = rated(545);
    both.pull_requests = vec![600];
    both.branches = vec!["feat/545-slug".to_owned()];
    let page = render_page(&[both], &Gate::Off).unwrap();
    assert_eq!(headings(&page), ["## In progress (1)"]);
    assert!(page.contains("| #600, `feat/545-slug` |"), "{page}");
}

#[test]
fn a_branch_does_not_override_a_section_that_comes_first() {
    let mut blocked = rated(3);
    blocked.blocked_by = vec![1];
    blocked.branches = vec!["feat/3-slug".to_owned()];
    let page = render_page(&[blocked], &Gate::Off).unwrap();
    assert_eq!(headings(&page), ["## Blocked (1)"]);
}

#[test]
fn every_page_of_branches_is_read() {
    let gh = FakeGh::new(&payload(&[node(545, "", false)]));
    std::fs::write(
        gh.dir.path().join("branches.json"),
        r#"{"data":{"repository":{"refs":{"pageInfo":{"hasNextPage":true,"endCursor":"B1"},"nodes":[{"name":"main"}]}}}}"#,
    )
    .unwrap();
    std::fs::write(
        gh.dir.path().join("next-branches.json"),
        r#"{"data":{"repository":{"refs":{"pageInfo":{"hasNextPage":false},"nodes":[{"name":"feat/545-slug"}]}}}}"#,
    )
    .unwrap();
    let issues = from_gh(gh.dir.path(), &gh.program.display().to_string(), "o", "r").unwrap();
    assert_eq!(issues[0].branches, ["feat/545-slug"]);
    let (code, out, _) = gh.run(&["render"]);
    assert_eq!(code, 0);
    assert!(out.contains("## In progress (1)"), "{out}");
}

mod migration;
mod readiness;
mod shipped;
mod status;
