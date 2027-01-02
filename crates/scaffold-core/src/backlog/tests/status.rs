//! The native Status gate (#757): with `--gate status`, only an issue whose Status is in the planned or started category
//! is ranked, whatever an issue field of the same name says.

use super::*;

fn at(mut issue: Issue, name: &str, key: &str) -> Issue {
    issue.status = Some(Status {
        name: name.to_owned(),
        key: key.to_owned(),
    });
    issue
}

fn todo(number: u64) -> Issue {
    at(rated(number), "Todo", PLANNED)
}

fn with_status(mut entry: Value, name: &str, key: &str) -> Value {
    entry["status"] = json!({"name": name, "category": {"key": key}});
    entry
}

#[test]
fn the_query_reads_the_status_and_its_category_key() {
    assert!(
        QUERY.contains("status { name category { key } }"),
        "{QUERY}"
    );
}

#[test]
fn the_status_is_read_with_its_category_key_and_a_null_status_is_none() {
    let issues = parse_issues(&payload(&[
        with_status(node(1, "work", false), "Todo", PLANNED),
        node(2, "work", false),
        {
            let mut entry = node(3, "work", false);
            entry["status"] = Value::Null;
            entry
        },
    ]))
    .unwrap();
    assert_eq!(
        issues[0].status,
        Some(Status {
            name: "Todo".to_owned(),
            key: PLANNED.to_owned()
        })
    );
    assert_eq!(issues[1].status, None, "no status field");
    assert_eq!(issues[2].status, None, "a null status");
}

#[test]
fn only_a_planned_or_started_status_passes_the_gate() {
    assert!(Gate::Status.admits(&todo(1)));
    assert!(Gate::Status.admits(&at(rated(2), "In progress", STARTED)));
    assert!(Gate::Status.admits(&at(rated(3), "In review", STARTED)));
    for (number, name, key) in [
        (4, "Backlog", "backlog"),
        (5, "Draft", "backlog"),
        (6, "Done", "completed"),
        (7, "Not planned", "not_planned"),
        (8, "Duplicate", "duplicate"),
    ] {
        assert!(
            !Gate::Status.admits(&at(rated(number), name, key)),
            "{name}"
        );
    }
    assert!(!Gate::Status.admits(&rated(9)), "no status is not ready");
}

#[test]
fn the_category_key_decides_not_the_name() {
    assert!(Gate::Status.admits(&at(rated(1), "Ready to start", PLANNED)));
    assert!(!Gate::Status.admits(&at(rated(2), "Todo", "backlog")));
}

#[test]
fn an_issue_field_named_status_does_not_change_the_status_gate() {
    let mut field_says_todo = at(rated(1), "Backlog", "backlog");
    field_says_todo
        .selects
        .insert("Status".to_owned(), "Todo".to_owned());
    assert!(!Gate::Status.admits(&field_says_todo));

    let mut field_says_backlog = todo(2);
    field_says_backlog
        .selects
        .insert("Status".to_owned(), "Backlog".to_owned());
    assert!(Gate::Status.admits(&field_says_backlog));
}

#[test]
fn an_issue_not_at_a_ready_status_waits_for_review_after_every_other_section() {
    assert_eq!(section(&rated(1), &Gate::Status), Section::Review);
    assert_eq!(section(&todo(2), &Gate::Status), Section::Ranked);
    let mut blocked = rated(3);
    blocked.blocked_by = vec![1];
    assert_eq!(section(&blocked, &Gate::Status), Section::Blocked);
}

#[test]
fn the_status_page_says_which_statuses_are_ranked() {
    let backlog = at(rated(2), "Backlog", "backlog");
    let page = render_page(&[todo(1), backlog], &Gate::Status).unwrap();
    assert_eq!(headings(&page), ["## Needs review (1)", "## High (1)"]);
    assert!(
        page.contains(
            "The issue's Status is not in the planned or started category (`Todo`, `In progress` or `In review` by default)"
        ),
        "{page}"
    );
    assert!(!page.contains("is not `Ready`"), "{page}");
    assert!(page.contains(", 1 waiting on review."), "{page}");
}

#[test]
fn no_issue_with_a_status_is_a_warning() {
    let warning = "warning: no issue carries a native Status, so every open issue waits under Needs review; check that issue statuses are enabled for the repository";
    assert_eq!(Gate::Status.unseen(&[rated(1)]).as_deref(), Some(warning));
    assert_eq!(Gate::Status.unseen(&[rated(1), todo(2)]), None);
}

#[test]
fn a_category_key_the_gate_does_not_know_is_reported() {
    for key in [
        "backlog",
        PLANNED,
        STARTED,
        "completed",
        "not_planned",
        "duplicate",
    ] {
        assert_eq!(Gate::Status.unknown(&at(rated(1), "x", key)), None, "{key}");
    }
    assert_eq!(
        Gate::Status.unknown(&rated(2)),
        None,
        "no status is not unknown"
    );
    assert_eq!(
        Gate::Status.unknown(&at(rated(3), "Parked", "parked")),
        Some(
            "Status \"Parked\" has the category key \"parked\", which the gate does not know"
                .to_owned()
        )
    );
}

#[test]
fn the_gate_flag_takes_status_only_and_not_with_readiness() {
    assert_eq!("status".parse::<GateName>(), Ok(GateName::Status));
    assert_eq!(
        "Status".parse::<GateName>().map_err(|e| e.to_string()),
        Err("--gate must be status, not \"Status\"".to_owned())
    );
    assert_eq!(Gate::choose(None, None), Ok(Gate::Off));
    assert_eq!(Gate::choose(Some(GateName::Status), None), Ok(Gate::Status));
    assert_eq!(
        Gate::choose(None, Some("Readiness".to_owned())),
        Ok(Gate::Field("Readiness".to_owned()))
    );
    assert_eq!(
        Gate::choose(Some(GateName::Status), Some("Readiness".to_owned()))
            .map_err(|e| e.to_string()),
        Err("give --gate or --readiness, not both".to_owned())
    );
    assert_eq!(Gate::Status.field(), None);
}

#[test]
fn render_and_publish_under_the_status_gate_rank_a_todo_issue() {
    let gh = FakeGh::new(&payload(&[
        with_status(node(1, "work", false), "Todo", PLANNED),
        with_status(node(2, "work", false), "Backlog", "backlog"),
    ]));
    let (code, out, err) = gh.run(&["render", "--gate", "status"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("## Needs review (1)"), "{out}");
    assert!(out.contains("## High (1)"), "{out}");
    let (code, _, err) = gh.run(&["publish", "--gate", "status"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(gh.body().contains("## High (1)"), "{}", gh.body());
}
