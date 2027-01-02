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

mod error;
pub mod migrate;
mod page;
mod publish;
mod readiness;
mod shipped;
mod tracker;

pub use error::BacklogError;
pub use page::{Section, render_page, section};
pub use publish::{Action, MAX_BODY, Outcome, Request, TITLE, command, page_issue, publish};
pub use readiness::{
    BACKLOG, BACKLOG_CATEGORY, BothGates, CATEGORIES, Gate, GateName, PLANNED, READINESS, READY,
    STARTED, Status, UnknownGate,
};
pub use shipped::{SHIPPED_QUERY, Shipped, shipped, shipped_reason};
pub use tracker::{
    BRANCH_TYPES, BRANCHES_QUERY, MAX_PAGES, QUERY, branch_issue, from_gh, load, parse_issues,
    parse_page, repository,
};
use tracker::{graphql, run};

const TEMPLATE: &str = include_str!("../assets/backlog.md.j2");
/// The first line of the published page, and how `publish` finds the issue that holds it. An HTML comment, so GitHub
/// does not show it.
pub const MARKER: &str = "<!-- pantheon-scaffold:backlog -->";
/// The native issue type of generated dashboards and tracking pages, which are not work.
pub const DASHBOARD_TYPE: &str = "Dashboard";
/// The issue type that is finished in parts: its sub-issues, not one pull request, say when it is done.
pub const FEATURE: &str = "Feature";
/// The label that moves an issue to "Needs a person": its next step is a decision or an action only a person can take.
pub const HUMAN_LABEL: &str = "needs-human";
/// The line an issue closed as not planned carries, naming the record that explains the refusal.
pub const NOT_DOING: &str = "Not-doing:";
/// The line an issue closed as not planned carries when it is a redirect rather than a refusal: the issue that does the work.
pub const SUPERSEDED: &str = "Superseded-by:";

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

#[cfg(test)]
mod tests;
