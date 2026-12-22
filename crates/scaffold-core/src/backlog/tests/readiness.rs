//! The `Readiness` gate (#684): with a field named, only an issue whose value is `Ready` is ranked.

use super::*;

const FIELD: &str = "Readiness";

fn gate() -> Gate {
    Gate::from(Some(FIELD.to_owned()))
}

fn with_readiness(mut issue: Issue, value: &str) -> Issue {
    issue.selects.insert(FIELD.to_owned(), value.to_owned());
    issue
}

fn ready(number: u64) -> Issue {
    with_readiness(rated(number), READY)
}

#[test]
fn no_field_named_is_no_gate() {
    assert_eq!(Gate::from(None), Gate::Off);
    assert_eq!(Gate::default(), Gate::Off);
    assert_eq!(gate().field(), Some(FIELD));
    assert_eq!(Gate::Off.field(), None);
}

#[test]
fn the_value_of_any_other_field_is_read_by_its_name() {
    let mut entry = node(3, "work", false);
    entry["issueFieldValues"]["nodes"]
        .as_array_mut()
        .unwrap()
        .extend([
            json!({"field": {"name": FIELD}, "value": READY}),
            json!({"field": {"name": "Start date"}, "value": ""}),
        ]);
    let issue = parse_issues(&payload(&[entry])).unwrap().remove(0);
    assert_eq!(
        issue.selects.get(FIELD).map(String::as_str),
        Some(READY),
        "{issue:?}"
    );
    assert!(
        !issue.selects.contains_key("Start date"),
        "an empty value is unset"
    );
    assert!(!issue.selects.contains_key("Priority"));
    assert_eq!(issue.priority.as_deref(), Some("High"));
}

#[test]
fn only_ready_passes_the_gate() {
    assert!(gate().admits(&ready(1)));
    assert!(!gate().admits(&with_readiness(rated(2), BACKLOG)));
    assert!(!gate().admits(&rated(3)), "an unset field is not ready");
    assert!(
        !Gate::from(Some("Other".to_owned())).admits(&ready(4)),
        "the gate reads the field it names"
    );
    assert!(Gate::Off.admits(&rated(5)));
}

#[test]
fn a_value_the_gate_does_not_know_is_reported() {
    assert_eq!(gate().unknown(&ready(1)), None);
    assert_eq!(gate().unknown(&with_readiness(rated(2), BACKLOG)), None);
    assert_eq!(gate().unknown(&rated(3)), None, "unset is not unknown");
    assert_eq!(
        gate().unknown(&with_readiness(rated(4), "Maybe")),
        Some("Readiness \"Maybe\" is not Backlog or Ready".to_owned())
    );
    assert_eq!(Gate::Off.unknown(&with_readiness(rated(5), "Maybe")), None);
}

#[test]
fn an_issue_that_is_not_ready_waits_for_review_after_every_other_section() {
    let review = rated(1);
    assert_eq!(section(&review, &gate()), Section::Review);
    assert_eq!(section(&review, &Gate::Off), Section::Ranked);
    assert_eq!(section(&ready(2), &gate()), Section::Ranked);

    let mut missing = rated(3);
    missing.effort = None;
    let mut human = rated(4);
    human.needs_human = true;
    let mut blocked = rated(5);
    blocked.blocked_by = vec![1];
    let mut progress = rated(6);
    progress.pull_requests = vec![50];
    let mut branch = rated(7);
    branch.branches = vec!["feat/7-x".to_owned()];
    let mut shipped = rated(8);
    shipped.merged_refs = vec![60];
    for (issue, expected) in [
        (missing, Section::Missing),
        (human, Section::Human),
        (blocked, Section::Blocked),
        (progress, Section::Progress),
        (branch, Section::Progress),
        (shipped, Section::Shipped),
    ] {
        assert_eq!(section(&issue, &gate()), expected, "#{}", issue.number);
    }
}

#[test]
fn the_gated_page_lists_issues_waiting_on_review_and_ranks_only_ready_ones() {
    let backlog = with_readiness(rated(2), BACKLOG);
    let mut human = rated(4);
    human.needs_human = true;
    let page = render_page(&[ready(1), backlog, rated(3), human], &gate()).unwrap();
    assert_eq!(
        headings(&page),
        [
            "## Needs a person (1)",
            "## Needs review (2)",
            "## High (1)"
        ]
    );
    assert!(
        page.contains("`Readiness` is not `Ready`"),
        "the section names the field: {page}"
    );
    assert!(
        page.contains(&format!(
            "| [#2](https://example.com/2) | {} | High | {} | 2026-01-01 | issue 2 |",
            pill("type", Some("Task")),
            pill("effort", Some("Low"))
        )),
        "{page}"
    );
    assert!(
        page.contains(
            "4 open: 0 missing a field, 1 waiting on a person, 0 blocked, 0 in progress, 0 possibly shipped, 2 waiting on review."
        ),
        "{page}"
    );
    assert_eq!(rows(&page).len(), 4);
}

#[test]
fn a_gated_page_with_every_issue_ready_has_no_review_section() {
    let page = render_page(&[ready(1)], &gate()).unwrap();
    assert_eq!(headings(&page), ["## High (1)"]);
    assert!(page.contains(", 0 waiting on review."), "{page}");
}

#[test]
fn without_a_gate_the_page_is_unchanged_whatever_the_field_says() {
    let issues = [rated(1), with_readiness(rated(2), BACKLOG), ready(3)];
    let plain: Vec<Issue> = issues
        .iter()
        .cloned()
        .map(|mut issue| {
            issue.selects.clear();
            issue
        })
        .collect();
    let page = render_page(&issues, &Gate::Off).unwrap();
    assert_eq!(page, render_page(&plain, &Gate::Off).unwrap());
    assert!(!page.contains("review"), "{page}");
    assert_eq!(headings(&page), ["## High (3)"]);
}

#[test]
fn a_field_no_issue_carries_is_a_warning() {
    let warning = "warning: no issue carries a value for the Readiness field, so every open issue waits under Needs review; check the field name";
    assert_eq!(gate().unseen(&[rated(1)]).as_deref(), Some(warning));
    let mut closed = ready(2);
    closed.state = "CLOSED".to_owned();
    assert_eq!(gate().unseen(&[rated(1), closed]), None, "any issue counts");
    assert_eq!(Gate::Off.unseen(&[rated(1)]), None);
}

#[test]
fn render_and_publish_under_a_gate_say_when_no_issue_carries_the_field() {
    let gh = FakeGh::new(&payload(&[node(1, "work", false)]));
    let (code, out, err) = gh.run(&["render", "--readiness", FIELD]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("## Needs review (1)"), "{out}");
    assert!(
        err.starts_with("warning: no issue carries a value for the Readiness field"),
        "{err}"
    );
    let (code, _, err) = gh.run(&["publish", "--readiness", FIELD]);
    assert_eq!(code, 0, "{err}");
    assert!(err.starts_with("warning: no issue carries"), "{err}");
    assert!(gh.body().contains("## Needs review (1)"), "{}", gh.body());
}

#[test]
fn a_gated_publish_where_the_field_is_set_says_nothing() {
    let mut entry = node(1, "work", false);
    entry["issueFieldValues"]["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"field": {"name": FIELD}, "value": READY}));
    let gh = FakeGh::new(&payload(&[entry]));
    let (code, _, err) = gh.run(&["publish", "--readiness", FIELD]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(gh.body().contains("## High (1)"), "{}", gh.body());
}
