//! `backlog migrate-status` (#757): an open issue whose field reads `Ready` and whose Status is in the backlog category, or
//! unset, moves to the repository's first planned status; nothing else moves, and nothing moves without `--apply`.

use super::*;

const FIELD: &str = "Readiness";

fn entry(number: u64, readiness: Option<&str>, status: Option<(&str, &str)>) -> Value {
    let mut entry = node(number, "work", false);
    if let Some(value) = readiness {
        entry["issueFieldValues"]["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"field": {"name": FIELD}, "value": value}));
    }
    if let Some((name, key)) = status {
        entry["status"] = json!({"name": name, "category": {"key": key}});
    }
    entry
}

fn todo() -> migrate::StatusOption {
    migrate::StatusOption {
        id: "IS_T".to_owned(),
        name: "Todo".to_owned(),
        key: PLANNED.to_owned(),
    }
}

#[test]
fn the_target_is_the_first_status_in_the_planned_category() {
    let statuses = migrate::parse_statuses(
        r#"{"data":{"repository":{"planningStatuses":{"nodes":[
            {"id":"IS_B","name":"Backlog","category":{"key":"backlog"}},
            {"id":"IS_R","name":"Ready to start","category":{"key":"planned"}},
            {"id":"IS_T","name":"Todo","category":{"key":"planned"}}]}}}}"#,
    )
    .unwrap();
    assert_eq!(statuses.len(), 3);
    assert_eq!(migrate::target(&statuses).unwrap().id, "IS_R");
    assert_eq!(
        migrate::target(&statuses[..1])
            .map_err(|e| e.to_string()),
        Err("the repository has no status in the planned category, so there is nothing to move an issue to".to_owned())
    );
    assert!(migrate::parse_statuses("not json").is_err());
    assert_eq!(
        migrate::parse_statuses(r#"{"data":{"repository":{"planningStatuses":null}}}"#).unwrap(),
        vec![],
        "statuses not enabled"
    );
}

#[test]
fn only_a_ready_open_work_issue_in_the_backlog_category_or_without_a_status_moves() {
    let mut closed = entry(7, Some(READY), Some(("Backlog", BACKLOG_CATEGORY)));
    closed["state"] = json!("CLOSED");
    let mut dashboard = entry(8, Some(READY), None);
    dashboard["issueType"] = json!({"name": DASHBOARD_TYPE});
    let issues = parse_issues(&payload(&[
        entry(9, Some(READY), None),
        entry(2, Some(READY), Some(("Draft", BACKLOG_CATEGORY))),
        entry(3, Some(READY), Some(("Todo", PLANNED))),
        entry(4, Some(READY), Some(("In progress", STARTED))),
        entry(5, Some(BACKLOG), Some(("Backlog", BACKLOG_CATEGORY))),
        entry(6, None, Some(("Backlog", BACKLOG_CATEGORY))),
        closed,
        dashboard,
    ]))
    .unwrap();
    let moves = migrate::moves(&issues, FIELD, &todo());
    assert_eq!(
        moves
            .iter()
            .map(|m| (m.number, m.id.as_str(), m.from.as_deref()))
            .collect::<Vec<_>>(),
        [(2, "I_2", Some("Draft")), (9, "I_9", None)],
        "sorted by number"
    );
    assert!(moves.iter().all(|m| m.to == todo()));
}

#[test]
fn without_apply_it_lists_the_moves_and_writes_nothing() {
    let gh = FakeGh::new(&payload(&[
        entry(1, Some(READY), Some(("Backlog", BACKLOG_CATEGORY))),
        entry(2, Some(READY), None),
        entry(3, Some(BACKLOG), Some(("Backlog", BACKLOG_CATEGORY))),
    ]));
    let (code, out, err) = gh.migrate(FIELD, false);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "#1 would move: Backlog -> Todo\n#2 would move: no status -> Todo\n2 issues would move to Todo; run it again with --apply to move them\n"
    );
    assert!(gh.status_calls().is_empty(), "{:?}", gh.status_calls());
}

#[test]
fn with_apply_it_sets_each_status_and_says_what_it_moved() {
    let gh = FakeGh::new(&payload(&[
        entry(1, Some(READY), Some(("Backlog", BACKLOG_CATEGORY))),
        entry(2, Some(READY), None),
    ]));
    let (code, out, err) = gh.migrate(FIELD, true);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "#1 moved: Backlog -> Todo\n#2 moved: no status -> Todo\nmoved 2 issues to Todo\n"
    );
    assert_eq!(
        gh.status_calls(),
        ["issue=I_1 status=IS_T", "issue=I_2 status=IS_T"]
    );
}

#[test]
fn a_second_run_has_nothing_to_move() {
    let gh = FakeGh::new(&payload(&[entry(1, Some(READY), Some(("Todo", PLANNED)))]));
    let (code, out, err) = gh.migrate(FIELD, true);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "nothing to move: no open issue reads Ready in Readiness with a Status in the backlog category or no Status\n"
    );
    assert!(gh.status_calls().is_empty());
}

#[test]
fn a_refused_write_stops_the_run_and_says_it_can_be_run_again() {
    let gh = FakeGh::new(&payload(&[
        entry(1, Some(READY), None),
        entry(2, Some(READY), None),
    ]));
    gh.put("set-fails", "");
    let (code, out, err) = gh.migrate(FIELD, true);
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert!(
        err.starts_with("#1: could not set the Status: status refused"),
        "{err}"
    );
    assert!(
        err.contains("the issues listed above were moved; run it again to move the rest"),
        "{err}"
    );
    assert_eq!(
        gh.status_calls(),
        ["issue=I_1 status=IS_T"],
        "it stops at the first refusal"
    );
}

#[test]
fn a_repository_without_a_planned_status_is_an_error() {
    let gh = FakeGh::new(&payload(&[entry(1, Some(READY), None)]));
    gh.put(
        "statuses.json",
        r#"{"data":{"repository":{"planningStatuses":{"nodes":[{"id":"IS_B","name":"Backlog","category":{"key":"backlog"}}]}}}}"#,
    );
    let (code, out, err) = gh.migrate(FIELD, false);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(
        err.contains("the repository has no status in the planned category"),
        "{err}"
    );
}
