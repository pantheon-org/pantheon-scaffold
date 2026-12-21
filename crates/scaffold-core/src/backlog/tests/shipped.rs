//! The "Possibly shipped" section: which references, boxes and sub-issues list an open issue, and which do not.

use super::*;

/// A cross-reference from a pull request, as `timelineItems` returns it.
fn reference(number: u64, state: &str, body: &str) -> Value {
    json!({"isCrossRepository": false, "source": {
        "__typename": "PullRequest", "number": number, "state": state, "merged": state == "MERGED", "body": body,
    }})
}

/// One open, rated Task node with the given cross-references and sub-issue counts.
fn referenced(
    number: u64,
    kind: &str,
    body: &str,
    references: &[Value],
    sub_issues: (u64, u64),
) -> Value {
    let mut node = node(number, body, false);
    node["issueType"] = json!({"name": kind});
    node["timelineItems"] = json!({"nodes": references});
    node["subIssuesSummary"] = json!({"total": sub_issues.0, "completed": sub_issues.1});
    node
}

fn parsed(node: Value) -> Issue {
    parse_issues(&payload(&[node])).unwrap().remove(0)
}

#[test]
fn a_merged_pull_request_that_says_refs_lists_the_issue_as_possibly_shipped() {
    let issue = parsed(referenced(
        5,
        "Task",
        "work",
        &[reference(60, "MERGED", "## What\nPart one.\n\nRefs #5")],
        (0, 0),
    ));
    assert_eq!(issue.merged_refs, [60]);
    assert_eq!(shipped(&issue), [Shipped::Merged(vec![60])]);
    assert_eq!(section(&issue, &Gate::Off), Section::Shipped);
    for refs in ["refs #5", "Ref: #5", "REFS  #5"] {
        let issue = parsed(referenced(
            5,
            "Task",
            "work",
            &[reference(61, "MERGED", refs)],
            (0, 0),
        ));
        assert_eq!(issue.merged_refs, [61], "{refs}");
    }
}

#[test]
fn a_mention_that_is_not_refs_does_not_count() {
    let release =
        "## Features\n* **backlog:** list issues ([#5](https://github.com/o/r/issues/5))\n";
    for body in [
        release,
        "Refs #55",
        "Refs #50",
        "see #5",
        "<!-- Refs #5 -->",
        "```\nRefs #5\n```",
        "Refs other/repo#5",
    ] {
        let issue = parsed(referenced(
            5,
            "Task",
            "work",
            &[reference(60, "MERGED", body)],
            (0, 0),
        ));
        assert!(issue.merged_refs.is_empty(), "{body:?} counted");
        assert_eq!(section(&issue, &Gate::Off), Section::Ranked, "{body:?}");
    }
}

#[test]
fn a_pull_request_from_another_repository_or_an_issue_does_not_count() {
    let mut elsewhere = reference(60, "MERGED", "Refs #5");
    elsewhere["isCrossRepository"] = json!(true);
    let from_issue = json!({"isCrossRepository": false, "source": {"__typename": "Issue", "number": 61, "state": "CLOSED"}});
    let issue = parsed(referenced(
        5,
        "Task",
        "work",
        &[elsewhere, from_issue],
        (0, 0),
    ));
    assert!(issue.merged_refs.is_empty());
    assert!(issue.pull_requests.is_empty());
}

#[test]
fn a_closing_keyword_for_the_same_issue_wins_over_refs() {
    let issue = parsed(referenced(
        5,
        "Task",
        "work",
        &[reference(60, "MERGED", "Closes #5\nRefs #5")],
        (0, 0),
    ));
    assert!(issue.merged_refs.is_empty());
}

#[test]
fn a_feature_is_judged_by_its_sub_issues_not_by_a_merged_refs() {
    let issue = parsed(referenced(
        5,
        "Feature",
        "work",
        &[reference(60, "MERGED", "Refs #5")],
        (2, 1),
    ));
    assert_eq!(issue.merged_refs, [60]);
    assert!(shipped(&issue).is_empty());
    assert_eq!(section(&issue, &Gate::Off), Section::Ranked);
}

#[test]
fn a_remaining_line_with_content_keeps_a_merged_refs_off_the_list() {
    let issue = parsed(referenced(
        5,
        "Task",
        "work",
        &[reference(60, "MERGED", "Refs #5\nRemaining: the docs page")],
        (0, 0),
    ));
    assert!(issue.merged_refs.is_empty());
    for empty in [
        "Refs #5\nRemaining:",
        "Refs #5\nRemaining:   ",
        "Refs #5\n<!-- Remaining: the docs -->",
    ] {
        let issue = parsed(referenced(
            5,
            "Task",
            "work",
            &[reference(60, "MERGED", empty)],
            (0, 0),
        ));
        assert_eq!(issue.merged_refs, [60], "{empty:?}");
    }
}

#[test]
fn an_open_pull_request_that_names_the_issue_keeps_it_in_progress() {
    let issue = parsed(referenced(
        5,
        "Task",
        "work",
        &[
            reference(60, "MERGED", "Refs #5"),
            reference(70, "OPEN", "Refs #5"),
        ],
        (0, 0),
    ));
    assert_eq!(issue.pull_requests, [70]);
    assert_eq!(section(&issue, &Gate::Off), Section::Progress);
    let release = parsed(referenced(
        5,
        "Task",
        "work",
        &[reference(71, "OPEN", "* list issues (#5)")],
        (0, 0),
    ));
    assert!(release.pull_requests.is_empty());
    let closed = parsed(referenced(
        5,
        "Task",
        "work",
        &[reference(72, "CLOSED", "Refs #5")],
        (0, 0),
    ));
    assert!(closed.pull_requests.is_empty() && closed.merged_refs.is_empty());
}

#[test]
fn an_open_pull_request_is_listed_once_when_it_also_closes_the_issue() {
    let mut node = referenced(
        5,
        "Task",
        "work",
        &[reference(70, "OPEN", "Closes #5")],
        (0, 0),
    );
    node["closedByPullRequestsReferences"] = json!({"nodes": [{"number": 70, "state": "OPEN"}]});
    assert_eq!(parsed(node).pull_requests, [70]);
}

#[test]
fn a_branch_or_a_blocker_comes_before_possibly_shipped() {
    let mut branch = parsed(referenced(
        5,
        "Task",
        "work",
        &[reference(60, "MERGED", "Refs #5")],
        (0, 0),
    ));
    branch.branches = vec!["feat/5-slug".to_owned()];
    assert_eq!(section(&branch, &Gate::Off), Section::Progress);
    let mut blocked = branch.clone();
    blocked.branches.clear();
    blocked.blocked_by = vec![1];
    assert_eq!(section(&blocked, &Gate::Off), Section::Blocked);
}

#[test]
fn every_acceptance_box_ticked_lists_the_issue() {
    let ticked = "## Acceptance criteria\n- [x] one\n- [X] two\n* [x] three\n<!-- - [ ] an example -->\n```\n- [ ] in a fence\n```\n\n## Conditions of satisfaction\nIt works.";
    let issue = parsed(referenced(5, "Task", ticked, &[], (0, 0)));
    assert!(issue.ticked);
    assert_eq!(shipped(&issue), [Shipped::Ticked]);
    for body in [
        "## Acceptance criteria\n- [x] one\n- [ ] two",
        "## Acceptance criteria\n* [ ] one\n- [x] two",
        "## Acceptance criteria\nprose only",
        "no section\n- [x] one",
    ] {
        assert!(
            !parsed(referenced(5, "Task", body, &[], (0, 0))).ticked,
            "{body:?}"
        );
    }
}

#[test]
fn a_star_or_capital_x_checkbox_counts_as_an_acceptance_item() {
    assert!(has_acceptance("## Acceptance criteria\n* [ ] one"));
    assert!(has_acceptance("## Acceptance criteria\n- [X] one"));
}

#[test]
fn a_feature_whose_sub_issues_are_all_closed_is_listed() {
    let issue = parsed(referenced(5, "Feature", "work", &[], (3, 3)));
    assert_eq!((issue.sub_issues, issue.open_sub_issues), (3, 0));
    assert_eq!(shipped(&issue), [Shipped::SubIssues(3)]);
    for (kind, counts) in [("Feature", (0, 0)), ("Feature", (3, 2)), ("Task", (3, 3))] {
        assert!(
            shipped(&parsed(referenced(5, kind, "work", &[], counts))).is_empty(),
            "{kind} {counts:?}"
        );
    }
}

#[test]
fn a_payload_without_the_new_fields_still_parses_and_lists_nothing_as_shipped() {
    let issue = parsed(node(5, "work", false));
    assert!(issue.merged_refs.is_empty() && !issue.ticked && issue.sub_issues == 0);
    assert!(shipped(&issue).is_empty());
}

#[test]
fn the_page_lists_possibly_shipped_issues_with_the_reason() {
    let merged = parsed(referenced(
        5,
        "Task",
        "work",
        &[
            reference(60, "MERGED", "Refs #5"),
            reference(61, "MERGED", "Refs #5"),
        ],
        (0, 0),
    ));
    let feature = parsed(referenced(6, "Feature", "work", &[], (2, 2)));
    let mut dashboard = parsed(referenced(7, "Dashboard", "work", &[], (1, 1)));
    dashboard.ticked = true;
    let page = render_page(&[rated(1), merged, feature, dashboard], &Gate::Off).unwrap();
    assert_eq!(headings(&page), ["## Possibly shipped (2)", "## High (1)"]);
    assert!(
        page.contains("| [#5](https://example.com/5) | merged #60, #61 |"),
        "{page}"
    );
    assert!(
        page.contains("| [#6](https://example.com/6) | all 2 sub-issues closed |"),
        "{page}"
    );
    assert!(page.contains(", 2 possibly shipped."), "{page}");
}

#[test]
fn the_reasons_read_as_one_cell() {
    let issue = Issue {
        kind: Some("Feature".to_owned()),
        ticked: true,
        sub_issues: 1,
        ..Issue::default()
    };
    assert_eq!(
        shipped_reason(&issue),
        "every acceptance box ticked; all 1 sub-issue closed"
    );
}

#[test]
fn render_reads_the_references_of_open_issues_with_a_second_query() {
    let gh = FakeGh::new(&payload(&[node(5, "work", false), node(6, "work", false)]));
    let shipped_page = json!({"data": {"repository": {"issues": {"pageInfo": {"hasNextPage": false}, "nodes": [
        {"number": 5, "subIssuesSummary": {"total": 0, "completed": 0},
         "timelineItems": {"nodes": [reference(60, "MERGED", "Refs #5")]}},
        {"number": 6, "subIssuesSummary": {"total": 0, "completed": 0},
         "timelineItems": {"nodes": [reference(70, "OPEN", "Refs #6")]}},
    ]}}}});
    std::fs::write(gh.dir.path().join("shipped.json"), shipped_page.to_string()).unwrap();
    let issues = from_gh(gh.dir.path(), &gh.program.display().to_string(), "o", "r").unwrap();
    assert_eq!(issues[0].merged_refs, [60]);
    assert_eq!(issues[1].pull_requests, [70]);
    let (code, out, _) = gh.run(&["render"]);
    assert_eq!(code, 0);
    assert!(out.contains("## Possibly shipped (1)"), "{out}");
    assert!(out.contains("## In progress (1)"), "{out}");
}

#[test]
fn the_reference_query_reads_open_issues_only_and_the_newest_references() {
    assert!(SHIPPED_QUERY.contains("states: [OPEN]"));
    assert!(SHIPPED_QUERY.contains("last: 50"));
    assert!(!QUERY.contains("timelineItems"));
}

#[test]
fn prose_drops_each_comment_and_fence_and_keeps_the_text_around_them() {
    assert_eq!(crate::backlog::shipped::prose("a<!-- b -->c"), "ac");
    assert_eq!(
        crate::backlog::shipped::prose("a<!-- b -->c<!--d-->e"),
        "ace"
    );
    assert_eq!(crate::backlog::shipped::prose("a<!-- never closed"), "a");
    assert_eq!(
        crate::backlog::shipped::prose("one\n```\nRefs #5\n```\ntwo"),
        "one\ntwo"
    );
}
