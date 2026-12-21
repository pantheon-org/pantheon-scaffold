//! The advisory ignores of this repository's `deny.toml` and the dates they are due for review.
//!
//! Every entry of `[advisories] ignore` is a table whose `reason` ends with `Review by DD-MM-YYYY`. `due` lists the entries
//! whose date is on or before today, in UTC, so an exception that was meant to be looked at again cannot sit unread
//! ([#703](https://github.com/pantheon-org/pantheon-scaffold/issues/703)). An entry with no such date is an error: it is a
//! defect in the file, not a date passing.

use std::fmt;
use std::io::Write;
use std::path::Path;

use time::{Date, Month, OffsetDateTime};

/// The file the command reads, under the repository root.
const SOURCE: &str = "deny.toml";

/// One advisory ignore with a review date.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Ignore {
    /// The advisory id, or the crate the entry names when it has no id.
    name: String,
    review_by: Date,
    reason: String,
}

/// Why an entry of `[advisories] ignore` cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
enum EntryError {
    /// The file is not TOML.
    Parse(String),
    /// The entry has no `reason` to carry a date: a plain string, or a table without one.
    NoReason { entry: String },
    /// The `reason` has no `Review by DD-MM-YYYY`.
    NoReviewDate { entry: String },
    /// The date does not exist, such as 31-02-2027.
    BadReviewDate { entry: String, date: String },
}

impl fmt::Display for EntryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(message) => write!(f, "{SOURCE} is not valid TOML: {message}"),
            Self::NoReason { entry } => write!(
                f,
                "{entry}: write it as a table with a reason that ends with \"Review by DD-MM-YYYY\""
            ),
            Self::NoReviewDate { entry } => {
                write!(f, "{entry}: end its reason with \"Review by DD-MM-YYYY\"")
            }
            Self::BadReviewDate { entry, date } => {
                write!(
                    f,
                    "{entry}: \"Review by {date}\" is not a real date (DD-MM-YYYY)"
                )
            }
        }
    }
}

/// `deny due`: exit 0 when no ignore is due, 1 when some are (one row each on `out`), 2 when the file cannot be read.
pub(crate) fn command(root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let text = match std::fs::read_to_string(root.join(SOURCE)) {
        Ok(text) => text,
        Err(error) => {
            let _ = writeln!(err, "{SOURCE}: {error}");
            return 2;
        }
    };
    let all = match ignores(&text) {
        Ok(all) => all,
        Err(problems) => {
            for problem in problems {
                let _ = writeln!(err, "{problem}");
            }
            return 2;
        }
    };
    let due = due(&all, today());
    if due.is_empty() {
        let _ = writeln!(
            out,
            "ok: no advisory ignore in {SOURCE} is due for review ({} checked)",
            all.len()
        );
        return 0;
    }
    for ignore in due {
        let _ = writeln!(
            out,
            "{}\treview by {}\t{}",
            ignore.name,
            day_month_year(ignore.review_by),
            ignore
                .reason
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    1
}

/// Reads every advisory ignore of `text`, or every reason why some cannot be read.
fn ignores(text: &str) -> Result<Vec<Ignore>, Vec<EntryError>> {
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| vec![EntryError::Parse(e.message().to_owned())])?;
    let entries = table
        .get("advisories")
        .and_then(|a| a.get("ignore"))
        .and_then(toml::Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let mut found = Vec::new();
    let mut problems = Vec::new();
    for value in entries {
        match ignore(value) {
            Ok(ignore) => found.push(ignore),
            Err(problem) => problems.push(problem),
        }
    }
    if problems.is_empty() {
        Ok(found)
    } else {
        Err(problems)
    }
}

/// One entry: a plain string is an id with nowhere to put a date; a table names its `id`, or its `crate` when it has none.
fn ignore(value: &toml::Value) -> Result<Ignore, EntryError> {
    let field = |key: &str| value.get(key).and_then(toml::Value::as_str);
    let name = value
        .as_str()
        .or_else(|| field("id"))
        .or_else(|| field("crate"))
        .unwrap_or("an entry with no id or crate")
        .to_owned();
    let Some(reason) = field("reason") else {
        return Err(EntryError::NoReason { entry: name });
    };
    let Some((day, month, year)) = review_date(reason) else {
        return Err(EntryError::NoReviewDate { entry: name });
    };
    let date = format!("{day}-{month}-{year}");
    let review_by = parse_date(&day, &month, &year).ok_or_else(|| EntryError::BadReviewDate {
        entry: name.clone(),
        date,
    })?;
    Ok(Ignore {
        name,
        review_by,
        reason: reason.to_owned(),
    })
}

/// The day, month and year of the last `Review by DD-MM-YYYY` in `reason`, in any case.
fn review_date(reason: &str) -> Option<(String, String, String)> {
    static DATE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)\breview by (\d{2})-(\d{2})-(\d{4})\b")
            .expect("the review-date pattern is a literal regex that compiles, as every test of this module shows")
    });
    let last = DATE.captures_iter(reason).last()?;
    Some((last[1].to_owned(), last[2].to_owned(), last[3].to_owned()))
}

/// A calendar date, or `None` for one that does not exist.
fn parse_date(day: &str, month: &str, year: &str) -> Option<Date> {
    let month = Month::try_from(month.parse::<u8>().ok()?).ok()?;
    Date::from_calendar_date(year.parse().ok()?, month, day.parse().ok()?).ok()
}

/// `DD-MM-YYYY`, as the file writes it.
fn day_month_year(date: Date) -> String {
    format!(
        "{:02}-{:02}-{}",
        date.day(),
        u8::from(date.month()),
        date.year()
    )
}

/// The ignores due on or before `today`, by date and then by name.
fn due(ignores: &[Ignore], today: Date) -> Vec<&Ignore> {
    let mut due: Vec<&Ignore> = ignores.iter().filter(|i| i.review_by <= today).collect();
    due.sort_by(|a, b| {
        a.review_by
            .cmp(&b.review_by)
            .then_with(|| a.name.cmp(&b.name))
    });
    due
}

/// Today in UTC. The only clock read in this module, in `command`.
fn today() -> Date {
    OffsetDateTime::now_utc().date()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u8, day: u8) -> Date {
        Date::from_calendar_date(year, Month::try_from(month).unwrap(), day).unwrap()
    }

    fn entry(id: &str, review: &str) -> String {
        format!("    {{ id = \"{id}\", reason = \"a reason. Review by {review}\" }},\n")
    }

    fn file(entries: &[String]) -> String {
        format!(
            "[graph]\nall-features = true\n\n[advisories]\nignore = [\n{}]\n",
            entries.concat()
        )
    }

    fn names(due: &[&Ignore]) -> Vec<String> {
        due.iter().map(|i| i.name.clone()).collect()
    }

    #[test]
    fn an_ignore_is_due_on_its_date_and_after_it_but_not_before() {
        let all = ignores(&file(&[
            entry("RUSTSEC-0000-0001", "20-03-2027"),
            entry("RUSTSEC-0000-0002", "21-03-2027"),
            entry("RUSTSEC-0000-0003", "22-03-2027"),
        ]))
        .unwrap();
        assert_eq!(
            names(&due(&all, date(2027, 3, 21))),
            ["RUSTSEC-0000-0001", "RUSTSEC-0000-0002"]
        );
    }

    #[test]
    fn due_ignores_come_out_by_date_then_by_name() {
        // 02-01-2027 sorts after 01-02-2026 as text and before it as a date, so a text sort fails here.
        let all = ignores(&file(&[
            entry("RUSTSEC-0000-0003", "02-01-2027"),
            entry("RUSTSEC-0000-0002", "01-02-2026"),
            entry("RUSTSEC-0000-0001", "01-02-2026"),
        ]))
        .unwrap();
        assert_eq!(
            names(&due(&all, date(2030, 1, 1))),
            [
                "RUSTSEC-0000-0001",
                "RUSTSEC-0000-0002",
                "RUSTSEC-0000-0003"
            ]
        );
    }

    #[test]
    fn the_last_review_by_counts_in_any_case_and_before_a_full_stop() {
        let text = file(&[
            "    { id = \"RUSTSEC-0000-0001\", reason = \"Reviewed 21-12-2026, review by 01-01-2027, then REVIEW BY 21-03-2027.\" },\n"
                .to_owned(),
        ]);
        let all = ignores(&text).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].review_by, date(2027, 3, 21));
    }

    #[test]
    fn an_ignore_keyed_by_crate_is_named_by_its_crate() {
        let text = file(&[
            "    { crate = \"humantime@2.4.0\", reason = \"Review by 01-01-2027\" },\n".to_owned(),
        ]);
        let all = ignores(&text).unwrap();
        assert_eq!(all[0].name, "humantime@2.4.0");
    }

    #[test]
    fn every_entry_that_cannot_carry_a_date_is_an_error_naming_it() {
        let text = file(&[
            "    \"RUSTSEC-0000-0001\",\n".to_owned(),
            "    { id = \"RUSTSEC-0000-0002\" },\n".to_owned(),
            "    { id = \"RUSTSEC-0000-0003\", reason = \"no date here\" },\n".to_owned(),
            entry("RUSTSEC-0000-0004", "31-02-2027"),
        ]);
        assert_eq!(
            ignores(&text).unwrap_err(),
            [
                EntryError::NoReason {
                    entry: "RUSTSEC-0000-0001".to_owned()
                },
                EntryError::NoReason {
                    entry: "RUSTSEC-0000-0002".to_owned()
                },
                EntryError::NoReviewDate {
                    entry: "RUSTSEC-0000-0003".to_owned()
                },
                EntryError::BadReviewDate {
                    entry: "RUSTSEC-0000-0004".to_owned(),
                    date: "31-02-2027".to_owned()
                },
            ]
        );
    }

    #[test]
    fn the_errors_say_what_to_write() {
        let entry = "RUSTSEC-0000-0001".to_owned();
        assert!(
            EntryError::NoReviewDate {
                entry: entry.clone()
            }
            .to_string()
            .contains("end its reason with \"Review by DD-MM-YYYY\"")
        );
        assert!(
            EntryError::NoReason { entry }
                .to_string()
                .contains("a reason that ends with \"Review by DD-MM-YYYY\"")
        );
    }

    #[test]
    fn a_file_with_no_ignores_has_nothing_due() {
        assert_eq!(ignores("[graph]\nall-features = true\n").unwrap(), []);
        assert_eq!(ignores("[advisories]\nyanked = \"deny\"\n").unwrap(), []);
    }

    #[test]
    fn text_that_is_not_toml_is_an_error() {
        assert!(matches!(
            ignores("[advisories\n").unwrap_err().as_slice(),
            [EntryError::Parse(_)]
        ));
    }

    fn run(text: Option<&str>) -> (i32, String, String) {
        let dir = tempfile::tempdir().unwrap();
        if let Some(text) = text {
            std::fs::write(dir.path().join(SOURCE), text).unwrap();
        }
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = command(dir.path(), &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn the_command_passes_when_nothing_is_due() {
        let (code, out, err) = run(Some(&file(&[entry("RUSTSEC-0000-0001", "01-01-2999")])));
        assert_eq!(code, 0, "{err}");
        assert!(out.starts_with("ok: "), "{out}");
    }

    #[test]
    fn the_command_lists_what_is_due_and_exits_1() {
        let (code, out, _) = run(Some(&file(&[
            entry("RUSTSEC-0000-0001", "01-01-2999"),
            entry("RUSTSEC-0000-0002", "01-01-2000"),
        ])));
        assert_eq!(code, 1);
        assert_eq!(
            out,
            "RUSTSEC-0000-0002\treview by 01-01-2000\ta reason. Review by 01-01-2000\n"
        );
    }

    #[test]
    fn the_command_exits_2_on_a_missing_file_or_a_bad_entry() {
        let (code, _, err) = run(None);
        assert_eq!(code, 2);
        assert!(err.starts_with("deny.toml: "), "{err}");

        let (code, out, err) = run(Some(&file(&["    \"RUSTSEC-0000-0001\",\n".to_owned()])));
        assert_eq!(code, 2);
        assert_eq!(out, "");
        assert!(
            err.contains("RUSTSEC-0000-0001: write it as a table"),
            "{err}"
        );
    }
}
