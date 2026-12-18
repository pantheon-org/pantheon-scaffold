//! The adoption history: what consumer repositories report about themselves, kept as dated files and read back as a
//! page.
//!
//! A consumer that opted in (`telemetry`, #532) pushes one report. [`receive`] validates it as data and keeps it as
//! `<data>/<owner>__<name>/<date>.json`, so a history is a folder of small files that diff and never get edited. The
//! date is the day it was received, not a day the report claims. A record is `verified` only when the verifier proved the
//! repository with a GitHub OIDC token; otherwise a repository name in a report is a claim, not a proof. [`render`] turns the files into the page and [`stale`] names a consumer
//! that reported and then went silent. Nothing here reads GitHub, and a repository that never reported is invisible.
//!
//! The shape of a report is `docs/adoption-report.schema.json`; [`Report`] is the same shape, and a test keeps the two
//! in step.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::Date;
use time::macros::format_description;

/// The only version of the report this receiver accepts.
pub const SCHEMA_VERSION: u32 = 1;
/// A comment body longer than this is refused before it is parsed.
pub const MAX_BODY_BYTES: usize = 4096;
/// The longest any text in a report may be.
pub const MAX_TEXT: usize = 200;
/// The most entries any list in a report may hold.
pub const MAX_LIST: usize = 100;

/// A calendar date given as `YYYY-MM-DD`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IsoDate(pub Date);

impl FromStr for IsoDate {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        parse_date(text).map(Self)
    }
}

/// A positive number of weeks for `adoption stale --weeks`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Weeks(pub u32);

impl FromStr for Weeks {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.parse::<u32>() {
            Ok(n) if n > 0 => Ok(Self(n)),
            _ => Err(format!(
                "--weeks needs a positive number of weeks, not {text:?}"
            )),
        }
    }
}

fn parse_date(text: &str) -> Result<Date, String> {
    Date::parse(text, format_description!("[year]-[month]-[day]"))
        .map_err(|_| format!("{text:?} is not a date written YYYY-MM-DD"))
}

/// A Builtin the consumer left out, and why when it said.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeftOut {
    /// The Builtin's name.
    pub name: String,
    /// The reason recorded in the consumer's `scaffold.pkl`, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// What a consumer says about itself. No file contents, secrets or authors: only what `doctor --json` and the manifest
/// already hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    /// Always [`SCHEMA_VERSION`].
    pub schema_version: u32,
    /// `owner/name`, as the reporter claims.
    pub repository: String,
    /// The package version the consumer renders from.
    pub package_version: String,
    /// The runner version the consumer pins.
    pub runner_version: String,
    /// `rust`, `typescript` and so on.
    pub ecosystem: String,
    /// The option values set in `scaffold.pkl`; each a string, a number or a boolean.
    pub options: BTreeMap<String, Value>,
    /// The Builtins loaded: every one the render did not leave out, whether or not it renders a file.
    pub builtins_present: Vec<String>,
    /// The Builtins that render at least one file, a subset of `builtins_present`. A report sent before the field existed
    /// holds none, which is not the same as an empty list: it cannot say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builtins_rendered: Option<Vec<String>>,
    /// The Builtins left out.
    pub builtins_left_out: Vec<LeftOut>,
    /// The file names of the Presets, not their contents.
    pub presets: Vec<String>,
    /// How many files differ from what the package renders.
    pub drifted_files: u32,
    /// The tools detected in the repository.
    pub tools: Vec<String>,
    /// Whether `check` passes.
    pub check_passes: bool,
}

/// A report as it was kept: the day it arrived, and that nobody proved who sent it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    /// The day the receiver kept it, `YYYY-MM-DD`.
    pub received: String,
    /// Always false: the name in a report is a claim.
    pub verified: bool,
    /// The report itself.
    pub report: Report,
}

fn short(label: &str, text: &str) -> Result<(), String> {
    if text.is_empty() || text.chars().count() > MAX_TEXT {
        return Err(format!("{label} must be 1 to {MAX_TEXT} characters"));
    }
    if text.chars().any(char::is_control) {
        return Err(format!("{label} must not hold control characters"));
    }
    Ok(())
}

fn names(label: &str, list: &[String]) -> Result<(), String> {
    if list.len() > MAX_LIST {
        return Err(format!("{label} holds more than {MAX_LIST} entries"));
    }
    list.iter().try_for_each(|item| short(label, item))
}

/// `owner/name`, each part made of the characters GitHub allows, so it is safe as a file name once the slash is replaced.
fn slug(repository: &str) -> Result<String, String> {
    let ok = |part: &str| {
        !part.is_empty()
            && part.len() <= 100
            && part != "."
            && part != ".."
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    match repository.split_once('/') {
        Some((owner, name)) if ok(owner) && ok(name) => Ok(format!("{owner}__{name}")),
        _ => Err(format!("repository {repository:?} is not owner/name")),
    }
}

impl Report {
    /// Checks the report against the rules the schema states.
    ///
    /// # Errors
    ///
    /// Returns a message naming the first field that breaks a rule.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(format!(
                "schema_version must be {SCHEMA_VERSION}, not {}",
                self.schema_version
            ));
        }
        slug(&self.repository)?;
        short("package_version", &self.package_version)?;
        short("runner_version", &self.runner_version)?;
        short("ecosystem", &self.ecosystem)?;
        if self.options.len() > MAX_LIST {
            return Err(format!("options holds more than {MAX_LIST} entries"));
        }
        for (key, value) in &self.options {
            short("an option name", key)?;
            match value {
                Value::String(text) => short(&format!("option {key}"), text)?,
                Value::Bool(_) | Value::Number(_) => {}
                _ => return Err(format!("option {key} must be a string, number or boolean")),
            }
        }
        names("builtins_present", &self.builtins_present)?;
        if let Some(rendered) = &self.builtins_rendered {
            names("builtins_rendered", rendered)?;
        }
        if self.builtins_left_out.len() > MAX_LIST {
            return Err(format!(
                "builtins_left_out holds more than {MAX_LIST} entries"
            ));
        }
        for left in &self.builtins_left_out {
            short("a left-out Builtin", &left.name)?;
            if let Some(reason) = &left.reason {
                short("a left-out reason", reason)?;
            }
        }
        names("presets", &self.presets)?;
        names("tools", &self.tools)
    }
}

/// The JSON inside the one fenced `json` block of a comment body.
///
/// # Errors
///
/// Returns a message when the body is too long, or holds no fenced `json` block, or more than one.
pub fn extract_json(body: &str) -> Result<&str, String> {
    if body.len() > MAX_BODY_BYTES {
        return Err(format!("the comment is longer than {MAX_BODY_BYTES} bytes"));
    }
    let mut blocks = Vec::new();
    let mut rest = body;
    while let Some(start) = rest.find("```json") {
        let after = &rest[start + "```json".len()..];
        let Some(end) = after.find("```") else {
            return Err("a ```json block is never closed".to_owned());
        };
        blocks.push(&after[..end]);
        rest = &after[end + 3..];
    }
    match blocks.as_slice() {
        [one] => Ok(one),
        [] => Err("the comment holds no ```json block".to_owned()),
        _ => Err("the comment holds more than one ```json block".to_owned()),
    }
}

/// Parses and validates a comment body as a report. The body is data: it is never run or interpolated.
///
/// # Errors
///
/// Returns a message when the body is not one valid report.
pub fn parse_body(body: &str) -> Result<Report, String> {
    let report: Report =
        serde_json::from_str(extract_json(body)?).map_err(|e| format!("not a report: {e}"))?;
    report.validate()?;
    Ok(report)
}

/// Keeps a report as `<data>/<owner>__<name>/<today>.json`, once per repository per day.
///
/// # Errors
///
/// Returns a message when the report is invalid, when one was already kept for that repository today, or when the file
/// cannot be written.
pub fn receive(body: &str, data: &Path, today: Date, verified: bool) -> Result<PathBuf, String> {
    let report = parse_body(body)?;
    let received = today.to_string();
    let dir = data.join(slug(&report.repository)?);
    let file = dir.join(format!("{received}.json"));
    if file.exists() {
        return Err(format!(
            "{} already reported on {received}: one accepted report per repository per day",
            report.repository
        ));
    }
    let record = Record {
        received,
        verified,
        report,
    };
    let text = serde_json::to_string_pretty(&record).map_err(|e| e.to_string())? + "\n";
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(file)
}

/// Every record under `data`, oldest first within each repository, repositories in name order.
///
/// # Errors
///
/// Returns a message when a file cannot be read or is not a valid record.
pub fn load(data: &Path) -> Result<Vec<Record>, String> {
    let mut files = Vec::new();
    if data.exists() {
        for folder in read_dir(data)? {
            if folder.is_dir() {
                files.extend(
                    read_dir(&folder)?
                        .into_iter()
                        .filter(|p| p.extension().is_some_and(|e| e == "json")),
                );
            }
        }
    }
    files.sort();
    let mut records = Vec::new();
    for file in files {
        let text =
            std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let record: Record =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
        parse_date(&record.received).map_err(|e| format!("{}: {e}", file.display()))?;
        record
            .report
            .validate()
            .map_err(|e| format!("{}: {e}", file.display()))?;
        records.push(record);
    }
    records.sort_by(|a, b| {
        (&a.report.repository, &a.received).cmp(&(&b.report.repository, &b.received))
    });
    Ok(records)
}

fn read_dir(dir: &Path) -> Result<Vec<PathBuf>, String> {
    std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .map(|entry| {
            entry
                .map(|e| e.path())
                .map_err(|e| format!("{}: {e}", dir.display()))
        })
        .collect()
}

/// The newest record of each repository.
fn latest<'a>(records: impl IntoIterator<Item = &'a Record>) -> Vec<&'a Record> {
    let mut by_repo: BTreeMap<&str, &Record> = BTreeMap::new();
    for record in records {
        let slot = by_repo.entry(&record.report.repository).or_insert(record);
        if record.received >= slot.received {
            *slot = record;
        }
    }
    by_repo.into_values().collect()
}

fn days_since(received: &str, today: Date) -> i64 {
    // `load` and `receive` only keep valid dates, so a failure here means a record built by hand.
    (today - parse_date(received).expect("a kept record has a valid date")).whole_days()
}

/// Consumers whose newest report is more than `weeks` weeks old on `today`, as `(repository, last report, days silent)`.
pub fn stale(records: &[Record], today: Date, weeks: u32) -> Vec<(String, String, i64)> {
    let limit = i64::from(weeks) * 7;
    latest(records)
        .into_iter()
        .filter_map(|r| {
            let days = days_since(&r.received, today);
            (days > limit).then(|| (r.report.repository.clone(), r.received.clone(), days))
        })
        .collect()
}

fn tally(items: impl IntoIterator<Item = String>) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for item in items {
        *counts.entry(item).or_default() += 1;
    }
    let mut list: Vec<_> = counts.into_iter().collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    list
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

fn option_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// The adoption page: the latest report of each consumer, the versions over time, the options and Builtins in use, and
/// the drifted files over time. `latest_release` is the newest release, when it is known, to count who is behind it.
pub fn render(records: &[Record], today: Date, latest_release: Option<&str>) -> String {
    let newest = latest(records);
    let mut page = String::from(
        "# Consumer adoption\n\nBuilt from the reports consumers push (see `docs/adoption.md`); nothing here is polled from GitHub, and a \
         repository that has not opted in is not listed. A record marked unverified is a claim; one marked verified came through the verifier, which checked the repository against a GitHub OIDC token.\n\n",
    );
    let _ = writeln!(page, "Rendered for {today}.\n");
    if records.is_empty() {
        page.push_str("No consumer has reported yet.\n");
        return page;
    }

    page.push_str("## Latest report per consumer\n\n");
    page.push_str("| Repository | Last report | Age (days) | Package | Runner | Ecosystem | Drifted files | `check` |\n");
    page.push_str("|---|---|---|---|---|---|---|---|\n");
    for r in &newest {
        let report = &r.report;
        let _ = writeln!(
            page,
            "| {} | {} | {} | {} | {} | {} | {} | {} |",
            cell(&report.repository),
            r.received,
            days_since(&r.received, today),
            cell(&report.package_version),
            cell(&report.runner_version),
            cell(&report.ecosystem),
            report.drifted_files,
            if report.check_passes {
                "passes"
            } else {
                "fails"
            },
        );
    }

    page.push_str("\n## Package versions over time\n\n");
    if let Some(release) = latest_release {
        let behind = newest
            .iter()
            .filter(|r| r.report.package_version != release)
            .count();
        let _ = writeln!(
            page,
            "{behind} of {} consumers are not on the latest release, {release}.\n",
            newest.len()
        );
    }
    page.push_str("| Date | Package versions in use that day |\n|---|---|\n");
    let dates: BTreeSet<&str> = records.iter().map(|r| r.received.as_str()).collect();
    for date in dates {
        let known = latest(records.iter().filter(|r| r.received.as_str() <= date));
        let versions = tally(known.iter().map(|r| r.report.package_version.clone()))
            .into_iter()
            .map(|(version, count)| format!("{version} ×{count}"))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(page, "| {date} | {} |", cell(&versions));
    }

    page.push_str("\n## Options and Builtins in use\n\n");
    page.push_str(
        "From each consumer's latest report. A difference several consumers share is demand; one that a single consumer has is a choice.\n\n",
    );
    let options = tally(newest.iter().flat_map(|r| {
        r.report
            .options
            .iter()
            .map(|(k, v)| format!("{k} = {}", option_text(v)))
            .collect::<Vec<_>>()
    }));
    section(&mut page, "Options set", &options, newest.len());
    rendered_section(&mut page, &newest);
    let left_out = tally(
        newest
            .iter()
            .flat_map(|r| r.report.builtins_left_out.iter().map(|l| l.name.clone()))
            .collect::<Vec<_>>(),
    );
    section(&mut page, "Builtins left out", &left_out, newest.len());

    page.push_str("\n## Drifted files over time\n\n| Repository | Reports (date: drifted files) |\n|---|---|\n");
    let mut series: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for r in records {
        series
            .entry(&r.report.repository)
            .or_default()
            .push(format!("{}: {}", r.received, r.report.drifted_files));
    }
    for (repository, points) in series {
        let _ = writeln!(page, "| {} | {} |", cell(repository), points.join(", "));
    }
    page
}

/// The Builtins that render a file, over the consumers whose report says (`builtins_rendered`); one that predates the field is left out.
fn rendered_section(page: &mut String, newest: &[&Record]) {
    let reporting: Vec<&Vec<String>> = newest
        .iter()
        .filter_map(|r| r.report.builtins_rendered.as_ref())
        .collect();
    let rendered = tally(
        reporting
            .iter()
            .flat_map(|list| list.iter().cloned())
            .collect::<Vec<_>>(),
    );
    page.push_str(
        "Builtins counted below are the ones that render at least one file (`builtins_rendered`), not every one a configuration loads (`builtins_present`). A consumer whose report predates the field is left out of the count.\n\n",
    );
    section(
        page,
        "Builtins that render files",
        &rendered,
        reporting.len(),
    );
}

fn section(page: &mut String, title: &str, rows: &[(String, usize)], consumers: usize) {
    let _ = writeln!(page, "### {title}\n");
    if rows.is_empty() {
        page.push_str("None.\n\n");
        return;
    }
    page.push_str("| Value | Consumers |\n|---|---|\n");
    for (name, count) in rows {
        let _ = writeln!(page, "| {} | {count} of {consumers} |", cell(name));
    }
    page.push('\n');
}

/// What the adoption command asks for.
#[derive(Debug)]
pub(crate) enum Action {
    Receive { body: PathBuf, verified: bool },
    Render { latest: Option<String> },
    Stale { weeks: u32 },
}

/// Runs one adoption action over the history in `data`.
pub(crate) fn command(
    action: Action,
    data: &Path,
    today: Date,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let result = match action {
        Action::Receive { body, verified } => std::fs::read_to_string(&body)
            .map_err(|e| format!("{}: {e}", body.display()))
            .and_then(|text| receive(&text, data, today, verified))
            .map(|file| {
                let _ = writeln!(out, "kept {}", file.display());
                0
            }),
        Action::Render { latest } => load(data).map(|records| {
            let _ = write!(out, "{}", render(&records, today, latest.as_deref()));
            0
        }),
        Action::Stale { weeks } => load(data).map(|records| {
            let silent = stale(&records, today, weeks);
            for (repository, last, days) in &silent {
                let _ = writeln!(
                    out,
                    "{repository} last reported {last}, {days} days ago (limit {} days)",
                    i64::from(weeks) * 7
                );
            }
            if silent.is_empty() {
                let _ = writeln!(out, "no consumer has been silent for more than {weeks} weeks");
                0
            } else {
                let _ = writeln!(
                    err,
                    "{} consumer(s) went silent: check whether each detached, broke its workflow or lost its key",
                    silent.len()
                );
                1
            }
        }),
    };
    result.unwrap_or_else(|message| {
        let _ = writeln!(err, "{message}");
        1
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"{
  "schema_version": 1,
  "repository": "pantheon-org/pantheon-adr",
  "package_version": "0.6.0",
  "runner_version": "0.6.0",
  "ecosystem": "rust",
  "options": {"toolchain": "1.96.1", "rustIdioms": true, "jobs": 2},
  "builtins_present": ["rust-ci", "hk"],
  "builtins_rendered": ["rust-ci"],
  "builtins_left_out": [{"name": "renovate", "reason": "uses Dependabot"}],
  "presets": ["rust-ci.pkl"],
  "drifted_files": 3,
  "tools": ["cargo", "mise"],
  "check_passes": true
}"#;

    fn body(json: &str) -> String {
        format!("Adoption report\n\n```json\n{json}\n```\n")
    }

    fn day(text: &str) -> Date {
        parse_date(text).unwrap()
    }

    fn record(repo: &str, received: &str, version: &str, drifted: u32) -> Record {
        let mut report = parse_body(&body(GOOD)).unwrap();
        report.repository = repo.to_owned();
        report.package_version = version.to_owned();
        report.drifted_files = drifted;
        Record {
            received: received.to_owned(),
            verified: false,
            report,
        }
    }

    #[test]
    fn a_good_report_parses() {
        let report = parse_body(&body(GOOD)).unwrap();
        assert_eq!(report.repository, "pantheon-org/pantheon-adr");
        assert_eq!(report.drifted_files, 3);
        assert_eq!(
            report.builtins_left_out[0].reason.as_deref(),
            Some("uses Dependabot")
        );
    }

    #[test]
    fn the_schema_and_the_struct_name_the_same_fields() {
        let schema: Value =
            serde_json::from_str(include_str!("../../../docs/adoption-report.schema.json"))
                .unwrap();
        let in_schema: BTreeSet<&str> = schema["properties"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let sample: Value = serde_json::from_str(GOOD).unwrap();
        let in_report: BTreeSet<&str> = sample
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(in_schema, in_report);
        let required: BTreeSet<&str> = schema["required"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        // `builtins_rendered` is described but optional: reports sent before it existed lack it.
        let mut required_and_rendered = required.clone();
        required_and_rendered.insert("builtins_rendered");
        assert_eq!(required_and_rendered, in_report);
        assert_eq!(schema["additionalProperties"], Value::Bool(false));
        assert_eq!(schema["properties"]["schema_version"]["const"], 1);
    }

    #[test]
    fn hostile_or_malformed_bodies_are_refused() {
        let cases: Vec<(String, &str)> = vec![
            ("no block here".to_owned(), "no ```json"),
            (format!("{}{}", body(GOOD), body(GOOD)), "more than one"),
            ("```json\n{".to_owned(), "never closed"),
            (body("not json"), "not a report"),
            (
                body(&GOOD.replace(
                    "\"check_passes\": true",
                    "\"check_passes\": true, \"extra\": 1",
                )),
                "not a report",
            ),
            (
                body(&GOOD.replace("\"schema_version\": 1", "\"schema_version\": 2")),
                "schema_version",
            ),
            (
                body(&GOOD.replace("pantheon-org/pantheon-adr", "../../etc/passwd")),
                "not owner/name",
            ),
            (
                body(&GOOD.replace("pantheon-org/pantheon-adr", "a/b/c")),
                "not owner/name",
            ),
            (
                body(&GOOD.replace("pantheon-org/pantheon-adr", "a/..")),
                "not owner/name",
            ),
            (body(&GOOD.replace("\"rust\"", "\"\"")), "ecosystem"),
            (
                body(&GOOD.replace("\"rust\"", "\"ru\\u0007st\"")),
                "control",
            ),
            (
                body(&GOOD.replace("\"jobs\": 2", "\"jobs\": [2]")),
                "option jobs",
            ),
            (
                body(&GOOD.replace(
                    "0.6.0\",\n  \"runner",
                    &format!("{}\",\n  \"runner", "9".repeat(201)),
                )),
                "package_version",
            ),
        ];
        for (text, expected) in cases {
            let error = parse_body(&text).unwrap_err();
            assert!(
                error.contains(expected),
                "{error:?} should mention {expected:?}"
            );
        }
    }

    #[test]
    fn a_block_may_be_followed_directly_by_other_text() {
        let text = "```json\n{}\n```json";
        assert_eq!(extract_json(text).unwrap(), "\n{}\n");
    }

    #[test]
    fn an_oversized_body_is_refused_before_parsing() {
        let big = format!("{}{}", body(GOOD), "x".repeat(MAX_BODY_BYTES));
        assert!(extract_json(&big).unwrap_err().contains("longer than"));
        let exactly = format!(
            "{}{}",
            body(GOOD),
            "x".repeat(MAX_BODY_BYTES - body(GOOD).len())
        );
        assert_eq!(exactly.len(), MAX_BODY_BYTES);
        assert!(extract_json(&exactly).is_ok());
    }

    #[test]
    fn lists_over_the_cap_are_refused() {
        let mut report = parse_body(&body(GOOD)).unwrap();
        report.tools = vec!["t".to_owned(); MAX_LIST];
        assert!(report.validate().is_ok());
        report.tools.push("t".to_owned());
        assert!(report.validate().unwrap_err().contains("tools"));
        report.tools.clear();
        let one = LeftOut {
            name: "b".into(),
            reason: None,
        };
        report.builtins_left_out = vec![one.clone(); MAX_LIST];
        assert!(report.validate().is_ok());
        report.builtins_left_out.push(one);
        assert!(report.validate().unwrap_err().contains("builtins_left_out"));
        report.builtins_left_out.clear();
        report.options = (0..MAX_LIST)
            .map(|i| (format!("o{i}"), Value::Bool(true)))
            .collect();
        assert!(report.validate().is_ok());
        report
            .options
            .insert("one-more".to_owned(), Value::Bool(true));
        assert!(report.validate().unwrap_err().contains("options"));
    }

    #[test]
    fn text_at_the_cap_is_allowed() {
        let mut report = parse_body(&body(GOOD)).unwrap();
        report.ecosystem = "e".repeat(MAX_TEXT);
        assert!(report.validate().is_ok());
        report.ecosystem.push('e');
        assert!(report.validate().is_err());
    }

    #[test]
    fn receive_keeps_one_file_per_repository_per_day() {
        let dir = tempfile::tempdir().unwrap();
        let file = receive(&body(GOOD), dir.path(), day("2026-12-17"), false).unwrap();
        assert_eq!(
            file,
            dir.path()
                .join("pantheon-org__pantheon-adr")
                .join("2026-12-17.json")
        );
        let kept: Record = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(kept.received, "2026-12-17");
        assert!(!kept.verified);
        let proven = receive(&body(GOOD), dir.path(), day("2026-12-19"), true).unwrap();
        let kept: Record =
            serde_json::from_str(&std::fs::read_to_string(&proven).unwrap()).unwrap();
        assert!(kept.verified);
        let again = receive(&body(GOOD), dir.path(), day("2026-12-17"), false).unwrap_err();
        assert!(again.contains("one accepted report per repository per day"));
        assert!(receive(&body(GOOD), dir.path(), day("2026-12-18"), false).is_ok());
    }

    #[test]
    fn receive_keeps_nothing_for_an_invalid_report() {
        let dir = tempfile::tempdir().unwrap();
        assert!(receive("nothing", dir.path(), day("2026-12-17"), false).is_err());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn load_reads_back_what_receive_kept_and_orders_it() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load(&dir.path().join("missing")).unwrap().is_empty());
        receive(&body(GOOD), dir.path(), day("2026-12-18"), false).unwrap();
        receive(&body(GOOD), dir.path(), day("2026-12-17"), false).unwrap();
        receive(
            &body(&GOOD.replace("pantheon-adr", "pantheon-journal")),
            dir.path(),
            day("2026-12-17"),
            false,
        )
        .unwrap();
        std::fs::write(dir.path().join("README.md"), "not a folder").unwrap();
        std::fs::write(
            dir.path()
                .join("pantheon-org__pantheon-adr")
                .join("notes.txt"),
            "skip",
        )
        .unwrap();
        let records = load(dir.path()).unwrap();
        let order: Vec<(&str, &str)> = records
            .iter()
            .map(|r| (r.report.repository.as_str(), r.received.as_str()))
            .collect();
        assert_eq!(
            order,
            [
                ("pantheon-org/pantheon-adr", "2026-12-17"),
                ("pantheon-org/pantheon-adr", "2026-12-18"),
                ("pantheon-org/pantheon-journal", "2026-12-17"),
            ]
        );
    }

    #[test]
    fn load_names_a_file_that_is_not_a_record() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("a__b");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("2026-12-17.json"), "{}").unwrap();
        assert!(load(dir.path()).unwrap_err().contains("2026-12-17.json"));
    }

    #[test]
    fn load_refuses_a_record_with_a_bad_date_or_report() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("a__b");
        std::fs::create_dir(&folder).unwrap();
        let mut bad = record("pantheon-org/x", "yesterday", "0.6.0", 0);
        std::fs::write(folder.join("x.json"), serde_json::to_string(&bad).unwrap()).unwrap();
        assert!(load(dir.path()).unwrap_err().contains("YYYY-MM-DD"));
        bad.received = "2026-12-17".to_owned();
        bad.report.schema_version = 9;
        std::fs::write(folder.join("x.json"), serde_json::to_string(&bad).unwrap()).unwrap();
        assert!(load(dir.path()).unwrap_err().contains("schema_version"));
    }

    #[test]
    fn stale_names_a_consumer_silent_longer_than_the_limit() {
        let records = vec![
            record("pantheon-org/old", "2026-10-01", "0.5.0", 0),
            record("pantheon-org/old", "2026-11-05", "0.5.2", 0),
            record("pantheon-org/new", "2026-12-16", "0.6.0", 0),
        ];
        // 2026-11-05 to 2026-12-17 is 42 days: exactly six weeks is not yet silent, one day more is.
        assert!(stale(&records, day("2026-12-17"), 6).is_empty());
        let later = stale(&records, day("2026-12-18"), 6);
        assert_eq!(
            later,
            [("pantheon-org/old".to_owned(), "2026-11-05".to_owned(), 43)]
        );
    }

    #[test]
    fn render_shows_the_four_views() {
        let records = vec![
            record("pantheon-org/a", "2026-12-10", "0.5.2", 5),
            record("pantheon-org/a", "2026-12-17", "0.6.0", 2),
            record("pantheon-org/b", "2026-12-12", "0.5.2", 0),
            record("pantheon-org/c", "2026-12-12", "0.5.2", 0),
        ];
        let page = render(&records, day("2026-12-17"), Some("0.6.0"));
        assert!(
            page.contains("| pantheon-org/a | 2026-12-17 | 0 | 0.6.0 |"),
            "{page}"
        );
        assert!(
            page.contains("| pantheon-org/b | 2026-12-12 | 5 | 0.5.2 |"),
            "{page}"
        );
        assert!(
            page.contains("2 of 3 consumers are not on the latest release, 0.6.0."),
            "{page}"
        );
        assert!(page.contains("| 2026-12-10 | 0.5.2 ×1 |"), "{page}");
        assert!(page.contains("| 2026-12-12 | 0.5.2 ×3 |"), "{page}");
        assert!(
            page.contains("| 2026-12-17 | 0.5.2 ×2, 0.6.0 ×1 |"),
            "{page}"
        );
        assert!(page.contains("| rustIdioms = true | 3 of 3 |"), "{page}");
        assert!(page.contains("| renovate | 3 of 3 |"), "{page}");
        assert!(
            page.contains("| pantheon-org/a | 2026-12-10: 5, 2026-12-17: 2 |"),
            "{page}"
        );
        assert!(page.contains("not listed"), "{page}");
    }

    #[test]
    fn render_counts_the_builtins_that_render_and_not_the_ones_only_loaded() {
        let mut a = record("pantheon-org/a", "2026-12-17", "0.6.0", 0);
        a.report.builtins_present = vec!["rust-ci".into(), "rust-idioms".into()];
        a.report.builtins_rendered = Some(vec!["rust-ci".into()]);
        let mut old = record("pantheon-org/b", "2026-12-17", "0.6.0", 0);
        old.report.builtins_rendered = None;
        let page = render(&[a, old], day("2026-12-17"), None);
        assert!(page.contains("### Builtins that render files"), "{page}");
        assert!(page.contains("| rust-ci | 1 of 1 |"), "{page}");
        assert!(!page.contains("| rust-idioms |"), "{page}");
    }

    #[test]
    fn a_report_without_builtins_rendered_still_parses_and_is_kept_without_the_field() {
        let report = parse_body(&body(
            &GOOD.replace("  \"builtins_rendered\": [\"rust-ci\"],\n", ""),
        ))
        .unwrap();
        assert_eq!(report.builtins_rendered, None);
        assert!(
            !serde_json::to_string(&report)
                .unwrap()
                .contains("builtins_rendered")
        );
    }

    #[test]
    fn render_without_a_release_skips_the_behind_count_and_says_when_empty() {
        let records = vec![record("pantheon-org/a", "2026-12-17", "0.6.0", 0)];
        assert!(!render(&records, day("2026-12-17"), None).contains("latest release"));
        assert!(render(&[], day("2026-12-17"), None).contains("No consumer has reported yet."));
    }

    #[test]
    fn render_escapes_table_separators_and_shows_a_failing_check() {
        let mut r = record("pantheon-org/a", "2026-12-17", "0.6.0|x", 0);
        r.report.check_passes = false;
        let page = render(&[r], day("2026-12-17"), None);
        assert!(page.contains("0.6.0\\|x"));
        assert!(page.contains("| fails |"));
    }

    #[test]
    fn dates_and_weeks_parse_strictly() {
        assert_eq!(
            "2026-12-17".parse::<IsoDate>().unwrap().0,
            day("2026-12-17")
        );
        assert!("17-12-2026".parse::<IsoDate>().is_err());
        assert_eq!("6".parse::<Weeks>().unwrap().0, 6);
        for bad in ["0", "-1", "x", ""] {
            assert!(bad.parse::<Weeks>().is_err());
        }
    }

    fn run_command(data: &Path, action: Action, today: &str) -> (i32, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = command(action, data, day(today), &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn the_command_receives_a_report_once_and_names_bad_input() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let file = dir.path().join("comment.md");
        std::fs::write(&file, body(GOOD)).unwrap();
        let (code, out, _) = run_command(
            &data,
            Action::Receive {
                body: file.clone(),
                verified: false,
            },
            "2026-10-01",
        );
        assert_eq!(code, 0);
        assert!(out.starts_with("kept "));
        let (code, _, err) = run_command(
            &data,
            Action::Receive {
                body: file,
                verified: false,
            },
            "2026-10-01",
        );
        assert_eq!(code, 1);
        assert!(err.contains("already reported"));
        let (code, _, err) = run_command(
            &data,
            Action::Receive {
                body: dir.path().join("missing"),
                verified: false,
            },
            "2026-10-01",
        );
        assert_eq!(code, 1);
        assert!(err.contains("missing"));
    }

    #[test]
    fn the_command_renders_and_checks_staleness() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let file = dir.path().join("comment.md");
        std::fs::write(&file, body(GOOD)).unwrap();
        run_command(
            &data,
            Action::Receive {
                body: file,
                verified: false,
            },
            "2026-10-01",
        );
        let (code, out, _) = run_command(
            &data,
            Action::Render {
                latest: Some("0.6.0".into()),
            },
            "2026-10-02",
        );
        assert_eq!(code, 0);
        assert!(out.contains("# Consumer adoption"));
        let (code, out, _) = run_command(&data, Action::Stale { weeks: 6 }, "2026-10-02");
        assert_eq!(code, 0);
        assert!(out.contains("no consumer has been silent for more than 6 weeks"));
        let (code, out, err) = run_command(&data, Action::Stale { weeks: 6 }, "2026-12-01");
        assert_eq!(code, 1);
        assert!(out.contains(
            "pantheon-org/pantheon-adr last reported 2026-10-01, 61 days ago (limit 42 days)"
        ));
        assert!(err.contains("1 consumer(s) went silent"));
        std::fs::write(
            data.join("pantheon-org__pantheon-adr")
                .join("2026-10-01.json"),
            "{",
        )
        .unwrap();
        let (code, _, err) = run_command(&data, Action::Stale { weeks: 6 }, "2026-12-01");
        assert_eq!(code, 1);
        assert!(err.contains("2026-10-01.json"));
    }
}
