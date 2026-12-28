//! Writing the page into its issue, and the runner's `backlog` command.

use std::io::Write;
use std::path::Path;

use super::{DASHBOARD_TYPE, Gate, Issue, from_gh, load, render_page, repository, run};

/// The title `publish` gives the issue it creates. A person may rename it: the marker, not the title, finds it.
pub const TITLE: &str = "Backlog";

/// The largest body GitHub accepts for an issue, in characters.
pub const MAX_BODY: usize = 65_536;

/// Pins the issue `publish` created, so it is the first thing on the issues page.
const PIN: &str = "mutation($id: ID!) { pinIssue(input: {issueId: $id}) { issue { number } } }";

/// What `publish` did, or would do with `--dry-run`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Unchanged(u64),
    Updated(u64),
    Created(u64),
}

/// The issue that holds the page: the oldest open issue whose body starts with [`MARKER`].
pub fn page_issue(issues: &[Issue]) -> Option<&Issue> {
    issues
        .iter()
        .filter(|issue| issue.is_open() && issue.page.is_some())
        .min_by_key(|issue| issue.number)
}

/// Two bodies are the same page when they differ only in line endings or trailing whitespace, which GitHub may add.
fn same_page(a: &str, b: &str) -> bool {
    let normal = |text: &str| text.replace("\r\n", "\n").trim_end().to_owned();
    normal(a) == normal(b)
}

/// Writes `page` into the page issue of `owner/name`: nothing when the body is already the page, an edit when it is not,
/// and a new issue when there is none. A page issue that is not pinned is pinned; a pin GitHub refuses (three issues are
/// already pinned, or the token cannot) is a warning on `err`, not a failure, because the page is still written.
///
/// # Errors
/// Returns an error when the page is longer than [`MAX_BODY`] characters, `gh api` fails, or the response to creating the issue does not name its number.
pub fn publish(
    root: &Path,
    program: &str,
    (owner, name): (&str, &str),
    issues: &[Issue],
    page: &str,
    err: &mut dyn Write,
) -> Result<Outcome, String> {
    if page.chars().count() > MAX_BODY {
        return Err(format!(
            "the page is {} characters, more than the {MAX_BODY} GitHub accepts in an issue body",
            page.chars().count()
        ));
    }
    let endpoint = format!("repos/{owner}/{name}/issues");
    let body = format!("body={page}");
    let (outcome, id, pinned) = match page_issue(issues) {
        Some(existing) => {
            let current = existing.page.as_deref().unwrap_or_default();
            let outcome = if same_page(current, page) {
                Outcome::Unchanged(existing.number)
            } else {
                let path = format!("{endpoint}/{}", existing.number);
                run(
                    program,
                    root,
                    &["api", "-X", "PATCH", &path, "-f", &body, "--jq", ".number"],
                )
                .map_err(|e| format!("gh api PATCH {path}: {e}"))?;
                Outcome::Updated(existing.number)
            };
            (outcome, existing.id.clone(), existing.pinned)
        }
        None => {
            let title = format!("title={TITLE}");
            let created = run(
                program,
                root,
                &[
                    "api",
                    "-X",
                    "POST",
                    &endpoint,
                    "-f",
                    &title,
                    "-f",
                    &body,
                    "--jq",
                    ".number, .node_id",
                ],
            )
            .map_err(|e| format!("gh api POST {endpoint}: {e}"))?;
            let mut lines = created.lines();
            let number = lines
                .next()
                .and_then(|line| line.trim().parse::<u64>().ok())
                .ok_or_else(|| {
                    format!(
                        "gh api POST {endpoint}: expected the new issue's number, got {created:?}"
                    )
                })?;
            let id = lines.next().unwrap_or_default().trim().to_owned();
            (Outcome::Created(number), id, false)
        }
    };
    if !pinned {
        let pin = run(
            program,
            root,
            &[
                "api",
                "graphql",
                "-f",
                &format!("query={PIN}"),
                "-f",
                &format!("id={id}"),
            ],
        );
        if let Err(message) = pin {
            let _ = writeln!(
                err,
                "warning: the backlog page was written but not pinned ({message}); pin it by hand from the issue's sidebar"
            );
        }
    }
    type_dashboards(root, program, (owner, name), issues, err);
    Ok(outcome)
}

/// The open Renovate dashboards whose type is not [`DASHBOARD_TYPE`]: the ones `publish` types.
fn untyped_dashboards(issues: &[Issue]) -> impl Iterator<Item = &Issue> {
    issues.iter().filter(|issue| {
        issue.is_open() && issue.dashboard && issue.kind.as_deref() != Some(DASHBOARD_TYPE)
    })
}

/// Gives each open Renovate dashboard the type [`DASHBOARD_TYPE`] (#435), because Renovate cannot set an issue type. Where the
/// repository has no such type nothing is sent; a type GitHub refuses, or drops (it ignores a type change from a token without
/// push access), is a warning on `err`, not a failure, because the page is still written. Only the type is sent, never a body.
fn type_dashboards(
    root: &Path,
    program: &str,
    (owner, name): (&str, &str),
    issues: &[Issue],
    err: &mut dyn Write,
) {
    let targets: Vec<&Issue> = untyped_dashboards(issues).collect();
    if targets.is_empty() {
        return;
    }
    let types_path = format!("repos/{owner}/{name}/issue-types");
    let types = match run(program, root, &["api", &types_path, "--jq", ".[].name"]) {
        Ok(types) => types,
        Err(message) => {
            let _ = writeln!(
                err,
                "warning: the issue types could not be read ({message}), so the Dependency Dashboard was not given the type {DASHBOARD_TYPE}"
            );
            return;
        }
    };
    if !types.lines().any(|t| t.trim() == DASHBOARD_TYPE) {
        return;
    }
    let field = format!("type={DASHBOARD_TYPE}");
    for issue in targets {
        let path = format!("repos/{owner}/{name}/issues/{}", issue.number);
        let set = run(
            program,
            root,
            &[
                "api",
                "-X",
                "PATCH",
                &path,
                "-f",
                &field,
                "--jq",
                ".type.name // empty",
            ],
        );
        match set {
            Ok(kind) if kind.trim() == DASHBOARD_TYPE => {}
            Ok(_) => {
                let _ = writeln!(
                    err,
                    "warning: GitHub did not set the type of #{}: it drops a type change from a token without push access, so give the workflow contents: write or set {DASHBOARD_TYPE} by hand",
                    issue.number
                );
            }
            Err(message) => {
                let _ = writeln!(
                    err,
                    "warning: the type of #{} was not set ({message}); set {DASHBOARD_TYPE} by hand from the issue's sidebar",
                    issue.number
                );
            }
        }
    }
}

/// What the runner's `backlog` command asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Print the backlog page.
    Render,
    /// Write the backlog page to its issue.
    Publish,
}

/// One parsed `backlog` command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request<'a> {
    pub action: Action,
    /// A saved payload of issues, read instead of the tracker.
    pub source: Option<&'a str>,
    /// Print the page and say what a publish would do, writing nothing.
    pub dry_run: bool,
    /// Whether only ready issues are ranked.
    pub gate: Gate,
}

/// Runs the parsed `backlog` command: `Render` prints the page; `Publish` writes it to the page issue, or with
/// `dry_run` prints it and says what it would do. Under a [`Gate`] it warns when no issue carries a value for the field. Returns the exit code: 0 done, 1 an error, 2 usage.
///
/// # Panics
///
/// Panics if the repository owner and name were not read when publishing, an internal invariant: publishing always reads the repository.
pub fn command(
    request: &Request,
    root: &Path,
    program: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let Request {
        action,
        source,
        dry_run,
        gate,
    } = request;
    let (action, source, dry_run) = (*action, *source, *dry_run);
    let result = (|| -> Result<Option<Outcome>, String> {
        let writes = action == Action::Publish && !dry_run;
        let repo = if source.is_none() || writes {
            Some(repository(root, program)?)
        } else {
            None
        };
        let issues = match (source, &repo) {
            (Some(file), _) => load(root, file)?,
            (None, Some((owner, name))) => from_gh(root, program, owner, name)?,
            (None, None) => unreachable!("a repository is read when there is no saved payload"),
        };
        if let Some(warning) = gate.unseen(&issues) {
            let _ = writeln!(err, "{warning}");
        }
        let page = render_page(&issues, gate)?;
        if action == Action::Render || dry_run {
            let _ = write!(out, "{page}");
            if dry_run {
                let target = match page_issue(&issues) {
                    Some(existing)
                        if same_page(existing.page.as_deref().unwrap_or_default(), &page) =>
                    {
                        format!("would leave #{} as it is", existing.number)
                    }
                    Some(existing) => format!("would update #{}", existing.number),
                    None => "would create and pin a new issue".to_owned(),
                };
                let _ = writeln!(err, "dry run: {target}");
                for dashboard in untyped_dashboards(&issues) {
                    let _ = writeln!(
                        err,
                        "dry run: would set the type {DASHBOARD_TYPE} on #{} where the repository has it",
                        dashboard.number
                    );
                }
            }
            return Ok(None);
        }
        let (owner, name) = repo.expect("publish reads the repository");
        publish(root, program, (&owner, &name), &issues, &page, err).map(Some)
    })();
    match result {
        Ok(None) => 0,
        Ok(Some(outcome)) => {
            let line = match outcome {
                Outcome::Unchanged(n) => format!("#{n} already shows the backlog; nothing written"),
                Outcome::Updated(n) => format!("updated the backlog in #{n}"),
                Outcome::Created(n) => format!("created the backlog issue #{n}"),
            };
            let _ = writeln!(out, "{line}");
            0
        }
        Err(message) => {
            let _ = writeln!(err, "{message}");
            1
        }
    }
}
