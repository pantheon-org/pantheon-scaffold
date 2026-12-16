//! The not-doing record. `docs/not-doing.yaml` is the source of truth and `docs/not-doing.md` is rendered from it, so the
//! page cannot describe a different set of decisions than the data.
//!
//! `check` fails when the committed page differs from the render, or when an entry is invalid. `due` lists the entries
//! whose review date has passed. Neither renders the clock, so the page is deterministic and the drift check never goes
//! red on its own.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use scaffold_core::equality::parse_yaml;
use scaffold_core::schema;
use scaffold_core::template;
use serde_json::{Map, Value, json};

/// The file a reader edits. Also named in the page's header.
pub const SOURCE: &str = "docs/not-doing.yaml";
/// The file `render` writes and `check` compares.
pub const PAGE: &str = "docs/not-doing.md";
/// The shape of [`SOURCE`], validated before anything is rendered.
pub const SCHEMA: &str = "docs/not-doing.schema.json";

const TEMPLATE: &str = include_str!("../assets/not-doing.md.j2");
/// What the not-doing command asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Render,
    Check,
    Due,
}

/// `render` writes [`PAGE`], `check` reports drift or invalid data, `due` lists the entries past their review date.
pub(crate) fn command(
    action: Action,
    root: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    match action {
        Action::Render => match render_file(root) {
            Ok(count) => {
                let _ = writeln!(out, "wrote {PAGE} ({count} {})", entries(count));
                0
            }
            Err(message) => {
                let _ = writeln!(err, "{message}");
                1
            }
        },
        Action::Check => match check(root) {
            Ok((drift, count, overdue)) => {
                if drift {
                    let _ = writeln!(
                        err,
                        "{PAGE} is not what {SOURCE} renders. Run:\n  cargo run -p scaffold-release -- not-doing render"
                    );
                    return 1;
                }
                let _ = writeln!(out, "{PAGE} is up to date ({count} {})", entries(count));
                warn_overdue(&overdue, err);
                0
            }
            Err(message) => {
                let _ = writeln!(err, "{message}");
                1
            }
        },
        Action::Due => match load(root) {
            Ok(entries) => {
                let overdue = due(&entries);
                if overdue.is_empty() {
                    let _ = writeln!(out, "nothing is due for review");
                    return 0;
                }
                for entry in &overdue {
                    let _ = writeln!(
                        out,
                        "{}  review_by {}  {}",
                        text(entry, "id"),
                        text(entry, "review_by"),
                        one_line(&text(entry, "what"))
                    );
                }
                let _ = writeln!(
                    err,
                    "{} entr{} past review: revisit each row of {PAGE} against the world, then update or clear its review_by",
                    overdue.len(),
                    if overdue.len() == 1 {
                        "y is"
                    } else {
                        "ies are"
                    }
                );
                1
            }
            Err(message) => {
                let _ = writeln!(err, "{message}");
                1
            }
        },
    }
}

fn render_file(root: &Path) -> Result<usize, String> {
    let entries = load(root)?;
    let count = entries.len();
    let page = render_page(&entries)?;
    std::fs::write(root.join(PAGE), page).map_err(|e| format!("{PAGE}: {e}"))?;
    Ok(count)
}

/// Whether the page on disk differs from the render, how many entries there are, and which are past review.
fn check(root: &Path) -> Result<(bool, usize, Vec<Value>), String> {
    let entries = load(root)?;
    let render = render_page(&entries)?;
    let on_disk = std::fs::read_to_string(root.join(PAGE)).unwrap_or_default();
    Ok((on_disk != render, entries.len(), due(&entries)))
}

fn warn_overdue(overdue: &[Value], err: &mut dyn Write) {
    if overdue.is_empty() {
        return;
    }
    let ids = overdue
        .iter()
        .map(|e| text(e, "id"))
        .collect::<Vec<_>>()
        .join(", ");
    let _ = writeln!(
        err,
        "warning: {} entr{} past review ({ids}); run `not-doing due` for the dates",
        overdue.len(),
        if overdue.len() == 1 {
            "y is"
        } else {
            "ies are"
        }
    );
}

/// Reads and validates the source, then returns its entries in render order: newest decision first, then by id.
fn load(root: &Path) -> Result<Vec<Value>, String> {
    let source =
        std::fs::read_to_string(root.join(SOURCE)).map_err(|e| format!("{SOURCE}: {e}"))?;
    let value = parse_yaml(&source).map_err(|e| format!("{SOURCE}: {e}"))?;

    let schema_text =
        std::fs::read_to_string(root.join(SCHEMA)).map_err(|e| format!("{SCHEMA}: {e}"))?;
    let schema_value: Value =
        serde_json::from_str(&schema_text).map_err(|e| format!("{SCHEMA}: {e}"))?;

    let mut problems = schema::validate(&value, &schema_value, "#");
    let entries = value
        .get("entries")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut ids = BTreeSet::new();
    for (i, entry) in entries.iter().enumerate() {
        let id = text(entry, "id");
        if !ids.insert(id.clone()) {
            problems.push(format!("#/entries/{i}/id: duplicate id {id:?}"));
        }
        if let Some(status) = entry.get("status").and_then(Value::as_str)
            && status != "active"
            && entry.get("superseded_by").is_none()
            && entry.get("expired_because").is_none()
        {
            problems.push(format!(
                "#/entries/{i}: status {status:?} needs superseded_by or expired_because"
            ));
        }
        for field in ["decided", "review_by"] {
            if let Some(date) = entry.get(field).and_then(Value::as_str)
                && parse_date(date).is_none()
            {
                problems.push(format!(
                    "#/entries/{i}/{field}: {date:?} is not a real date"
                ));
            }
        }
        if let Some(url) = entry.pointer("/decided_in/url").and_then(Value::as_str)
            && !url.starts_with("http://")
            && !url.starts_with("https://")
            && !root.join(url).exists()
        {
            problems.push(format!(
                "#/entries/{i}/decided_in/url: {url} does not exist"
            ));
        }
    }

    if !problems.is_empty() {
        return Err(format!(
            "{SOURCE}: {} problem(s):\n  {}",
            problems.len(),
            problems.join("\n  ")
        ));
    }

    Ok(sorted_and_flattened(entries))
}

/// The ids of the entries, for a caller that binds the record to the issues it refused. The source is validated first, so an
/// id this returns is one `not-doing check` would also accept, and a record that is wrong fails here rather than passing a
/// bad id through.
///
/// # Errors
///
/// Returns a message when `docs/not-doing.yaml` or its schema cannot be read or parsed, or when the record fails
/// validation.
pub fn ids(root: &Path) -> Result<BTreeSet<String>, String> {
    Ok(load(root)?.iter().map(|entry| text(entry, "id")).collect())
}

/// One line per entry, fields flattened and table-safe, then sorted so the page does not move with edit order.
fn sorted_and_flattened(mut entries: Vec<Value>) -> Vec<Value> {
    entries.sort_by(|a, b| {
        text(b, "decided")
            .cmp(&text(a, "decided"))
            .then_with(|| text(a, "id").cmp(&text(b, "id")))
    });
    entries
        .into_iter()
        .map(|entry| {
            let detail = entry
                .get("superseded_by")
                .or_else(|| entry.get("expired_because"))
                .and_then(Value::as_str)
                .map(one_line)
                .unwrap_or_default();
            let mut flat = Map::new();
            for field in ["id", "what", "why", "decided", "status", "reopen_if", "review_by"] {
                flat.insert(field.to_owned(), json!(one_line(&text(&entry, field))));
            }
            flat.insert("status_detail".to_owned(), json!(detail));
            flat.insert(
                "decided_in".to_owned(),
                json!({
                    "text": one_line(
                        entry
                            .pointer("/decided_in/text")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                    ),
                    "url": entry.pointer("/decided_in/url").and_then(Value::as_str).unwrap_or_default(),
                }),
            );
            Value::Object(flat)
        })
        .collect()
}

fn render_page(entries: &[Value]) -> Result<String, String> {
    let mut context = Map::new();
    context.insert("entries".to_owned(), Value::Array(entries.to_vec()));
    context.insert("source".to_owned(), json!(SOURCE));
    let mut page = template::render(PAGE, TEMPLATE, &context).map_err(|e| e.to_string())?;
    if !page.ends_with('\n') {
        page.push('\n');
    }
    Ok(page)
}

/// The entries with a `review_by` on or before today, oldest first so the most stale is read first.
fn due(entries: &[Value]) -> Vec<Value> {
    let today = today();
    let mut due: Vec<Value> = entries
        .iter()
        .filter(|entry| {
            entry
                .get("review_by")
                .and_then(Value::as_str)
                .and_then(parse_date)
                .is_some_and(|date| date <= today)
        })
        .cloned()
        .collect();
    due.sort_by_key(|entry| text(entry, "review_by"));
    due
}

/// Today in UTC, as `(year, month, day)`. The only clock read in this module, and only `due` and `check`'s warning use it.
fn today() -> (i32, u8, u8) {
    let now = time::OffsetDateTime::now_utc().date();
    (now.year(), u8::from(now.month()), now.day())
}

/// Parses `YYYY-MM-DD` into a comparable tuple, rejecting a month or day that cannot exist.
fn parse_date(text: &str) -> Option<(i32, u8, u8)> {
    let mut parts = text.split('-');
    let year = parts.next()?.parse::<i32>().ok()?;
    let month = parts.next()?.parse::<u8>().ok()?;
    let day = parts.next()?.parse::<u8>().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some((year, month, day))
}

fn text(entry: &Value, field: &str) -> String {
    entry
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// `entry` for one, `entries` for none or several.
fn entries(count: usize) -> &'static str {
    if count == 1 { "entry" } else { "entries" }
}

/// A value that sits in one Markdown table cell: no newline, no run of spaces, and no unescaped pipe.
fn one_line(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('|', "\\|")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, decided: &str, review_by: Option<&str>) -> Value {
        let mut value = json!({
            "id": id,
            "what": "something",
            "why": "a reason long enough",
            "decided": decided,
            "status": "active",
            "reopen_if": "the condition that would reopen it",
            "decided_in": { "text": "#1", "url": "https://example.com/1" },
        });
        if let Some(date) = review_by {
            value["review_by"] = json!(date);
        }
        value
    }

    #[test]
    fn newest_first_then_by_id() {
        let sorted = sorted_and_flattened(vec![
            entry("b", "2026-01-01", None),
            entry("a", "2026-01-01", None),
            entry("c", "2026-02-01", None),
        ]);
        let ids: Vec<String> = sorted.iter().map(|e| text(e, "id")).collect();
        assert_eq!(ids, ["c", "a", "b"]);
    }

    #[test]
    fn a_value_is_one_table_cell() {
        assert_eq!(one_line("  a\n b\tc  "), "a b c");
        assert_eq!(one_line("a | b"), "a \\| b");
    }

    #[test]
    fn dates_are_checked_not_just_matched() {
        assert_eq!(parse_date("2026-12-04"), Some((2026, 12, 4)));
        assert_eq!(parse_date("2026-13-04"), None);
        assert_eq!(parse_date("2026-12-32"), None);
        assert_eq!(parse_date("2026-12"), None);
        assert_eq!(parse_date("2026-12-04-05"), None);
    }

    #[test]
    fn due_keeps_the_oldest_first_and_drops_the_future() {
        let entries = vec![
            entry("later", "2026-01-01", Some("2099-01-01")),
            entry("second", "2026-01-01", Some("2020-02-01")),
            entry("first", "2026-01-01", Some("2020-01-01")),
            entry("none", "2026-01-01", None),
        ];
        let ids: Vec<String> = due(&entries).iter().map(|e| text(e, "id")).collect();
        assert_eq!(ids, ["first", "second"]);
    }
}
