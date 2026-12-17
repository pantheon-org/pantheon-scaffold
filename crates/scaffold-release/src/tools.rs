//! The hand-pinned tool values in `pkl/Tools.pkl` and the dates they were last verified.
//!
//! Every top-level `const` in `pkl/Tools.pkl` carries one marker in its doc comment: `verified: YYYY-MM-DD` for a value
//! pinned to an upstream release, commit, digest or URL, or `unpinned: <reason>` for a configuration constant that is not
//! pinned to an upstream version. `check` fails when a verified value is older than 90 days, when the date is not a real
//! date or is in the future, or when a constant carries neither marker, so a stale pin cannot keep rendering silently
//! ([#358](https://github.com/pantheon-org/pantheon-scaffold/issues/358)).

use std::io::Write;
use std::path::Path;

use time::{Date, Month, OffsetDateTime};

/// The file a reader edits and the check reads.
const SOURCE: &str = "pkl/Tools.pkl";
/// How old a `verified` date may be before the check refuses it.
const MAX_AGE_DAYS: i64 = 90;

/// `tools check`: reads [`SOURCE`] under `root` and reports whether every pinned value is fresh.
pub(crate) fn command(root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let path = root.join(SOURCE);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            let _ = writeln!(err, "{SOURCE}: {error}");
            return 1;
        }
    };
    match check_text(&text, today()) {
        Ok(count) => {
            let _ = writeln!(
                out,
                "ok: {count} pinned {} in {SOURCE} verified within {MAX_AGE_DAYS} days",
                value(count)
            );
            0
        }
        Err(problems) => {
            for problem in problems {
                let _ = writeln!(err, "{problem}");
            }
            1
        }
    }
}

/// Checks every top-level constant in `text` against `today`, returning the number of pinned values.
fn check_text(text: &str, today: Date) -> Result<usize, Vec<String>> {
    let mut problems = Vec::new();
    let mut saw_const = false;
    let mut pinned = 0;
    let mut doc: Vec<(usize, String)> = Vec::new();

    for (index, line) in text.lines().enumerate() {
        let line_no = index + 1;
        if let Some(comment) = line.strip_prefix("///") {
            doc.push((line_no, comment.trim().to_owned()));
            continue;
        }
        if line.trim().is_empty() {
            doc.clear();
            continue;
        }
        if let Some(name) = const_name(line) {
            saw_const = true;
            match inspect(name, line_no, &doc, today) {
                Ok(true) => pinned += 1,
                Ok(false) => {}
                Err(mut found) => problems.append(&mut found),
            }
            doc.clear();
            continue;
        }
        doc.clear();
    }

    if !saw_const {
        return Err(vec![format!("{SOURCE}: no top-level constants found")]);
    }
    if problems.is_empty() {
        Ok(pinned)
    } else {
        Err(problems)
    }
}

fn const_name(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("const ")?;
    let (name, _) = rest.split_once(':')?;
    let name = name.trim();
    (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .then_some(name)
}

/// Inspects one constant's doc comment: `Ok(true)` for a pinned value within the window, `Ok(false)` for an unpinned
/// configuration constant, and the problems when the marker or date is wrong.
fn inspect(
    name: &str,
    line_no: usize,
    doc: &[(usize, String)],
    today: Date,
) -> Result<bool, Vec<String>> {
    let mut problems = Vec::new();
    let mut verified: Option<(usize, &str)> = None;
    let mut unpinned: Option<(usize, &str)> = None;
    for (comment_line, comment) in doc {
        if let Some(value) = comment.strip_prefix("verified:") {
            if verified.is_some() {
                problems.push(format!(
                    "{SOURCE}:{comment_line}: const {name} has more than one `verified:` marker"
                ));
            } else {
                verified = Some((*comment_line, value.trim()));
            }
        } else if let Some(reason) = comment.strip_prefix("unpinned:") {
            if unpinned.is_some() {
                problems.push(format!(
                    "{SOURCE}:{comment_line}: const {name} has more than one `unpinned:` marker"
                ));
            } else {
                unpinned = Some((*comment_line, reason.trim()));
            }
        }
    }

    let pinned = verified.is_some();
    match (verified, unpinned) {
        (None, None) => problems.push(format!(
            "{SOURCE}:{line_no}: const {name} has neither `verified: YYYY-MM-DD` nor `unpinned: <reason>` in its doc comment"
        )),
        (Some(_), Some(_)) => problems.push(format!(
            "{SOURCE}:{line_no}: const {name} has both `verified:` and `unpinned:` markers"
        )),
        (Some((marker_line, date_text)), None) => match parse_date(date_text) {
            None => problems.push(format!(
                "{SOURCE}:{marker_line}: const {name} has verified date {date_text:?}, expected a real YYYY-MM-DD date"
            )),
            Some(date) if date > today => problems.push(format!(
                "{SOURCE}:{marker_line}: const {name} was verified on {date_text}, which is in the future"
            )),
            Some(date) => {
                let age = i64::from(today.to_julian_day() - date.to_julian_day());
                if age > MAX_AGE_DAYS {
                    problems.push(format!(
                        "{SOURCE}:{marker_line}: const {name} was verified on {date_text} ({age} days ago), older than {MAX_AGE_DAYS} days; check upstream and update its verified date"
                    ));
                }
            }
        },
        (None, Some((marker_line, reason))) => {
            if reason.is_empty() {
                problems.push(format!(
                    "{SOURCE}:{marker_line}: const {name} has an empty `unpinned:` reason"
                ));
            }
        }
    }

    if problems.is_empty() {
        Ok(pinned)
    } else {
        Err(problems)
    }
}

/// Today in UTC. The only clock read in this module, in `check`.
fn today() -> Date {
    OffsetDateTime::now_utc().date()
}

/// Parses `YYYY-MM-DD`, rejecting a month or day that cannot exist.
fn parse_date(text: &str) -> Option<Date> {
    let mut parts = text.split('-');
    let year = parts.next()?.parse::<i32>().ok()?;
    let month = parts.next()?.parse::<u8>().ok()?;
    let day = parts.next()?.parse::<u8>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let month = Month::try_from(month).ok()?;
    Date::from_calendar_date(year, month, day).ok()
}

/// `value` for one, `values` for none or several.
fn value(count: usize) -> &'static str {
    if count == 1 { "value" } else { "values" }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u8, day: u8) -> Date {
        Date::from_calendar_date(year, Month::try_from(month).unwrap(), day).unwrap()
    }

    fn text(marker: &str) -> String {
        format!("module test.Tools\n\n/// A tool.\n/// {marker}\nconst tool: String = \"1.0.0\"\n")
    }

    #[test]
    fn a_recent_date_passes_and_the_window_is_ninety_days() {
        let today = date(2026, 12, 16);
        assert_eq!(check_text(&text("verified: 2026-12-16"), today), Ok(1));
        assert_eq!(check_text(&text("verified: 2026-09-17"), today), Ok(1));
        let error = check_text(&text("verified: 2026-09-16"), today).unwrap_err();
        assert_eq!(error.len(), 1, "{error:?}");
        assert!(error[0].contains("91 days ago"), "{}", error[0]);
        assert!(error[0].contains("older than 90 days"), "{}", error[0]);
    }

    #[test]
    fn an_unpinned_constant_passes_without_a_date() {
        assert_eq!(
            check_text(
                &text("unpinned: configuration constant"),
                date(2026, 12, 16)
            ),
            Ok(0)
        );
        let error = check_text(&text("unpinned: "), date(2026, 12, 16)).unwrap_err();
        assert!(error[0].contains("empty `unpinned:` reason"), "{error:?}");
    }

    #[test]
    fn a_constant_without_a_marker_fails_even_with_other_doc_comments() {
        let source = "/// A tool.\nconst tool: String = \"1.0.0\"\n";
        let error = check_text(source, date(2026, 12, 16)).unwrap_err();
        assert!(error[0].contains("has neither"), "{error:?}");
    }

    #[test]
    fn a_marker_separated_from_the_constant_by_a_blank_line_is_not_attached() {
        let source = "/// verified: 2026-12-16\n\nconst tool: String = \"1.0.0\"\n";
        let error = check_text(source, date(2026, 12, 16)).unwrap_err();
        assert!(error[0].contains("has neither"), "{error:?}");
    }

    #[test]
    fn a_constant_cannot_have_both_markers_or_two_of_one() {
        let error = check_text(
            &text("verified: 2026-12-16\n/// unpinned: not a pin"),
            date(2026, 12, 16),
        )
        .unwrap_err();
        assert!(error[0].contains("has both"), "{error:?}");

        let error = check_text(
            &text("verified: 2026-12-16\n/// verified: 2026-12-15"),
            date(2026, 12, 16),
        )
        .unwrap_err();
        assert!(
            error[0].contains("more than one `verified:` marker"),
            "{error:?}"
        );
    }

    #[test]
    fn dates_are_checked_not_just_matched() {
        let today = date(2026, 12, 16);
        for bad in [
            "2026-02-30",
            "2026-13-01",
            "2026-12",
            "2026-12-16-01",
            "today",
        ] {
            let error = check_text(&text(&format!("verified: {bad}")), today).unwrap_err();
            assert!(
                error[0].contains("expected a real YYYY-MM-DD date"),
                "{bad}: {error:?}"
            );
        }
        let error = check_text(&text("verified: 2026-12-17"), today).unwrap_err();
        assert!(error[0].contains("in the future"), "{error:?}");
    }

    #[test]
    fn a_file_without_constants_is_refused() {
        let error = check_text("module test.Tools\n", date(2026, 12, 16)).unwrap_err();
        assert!(error[0].contains("no top-level constants"), "{error:?}");
    }

    #[test]
    fn every_pinned_value_is_counted() {
        let source = format!(
            "{}\n{}",
            text("verified: 2026-12-16"),
            text("verified: 2026-12-15")
        );
        assert_eq!(check_text(&source, date(2026, 12, 16)), Ok(2));
    }

    #[test]
    fn a_problem_names_the_line_it_is_on() {
        let source = "module test.Tools\n\n/// A tool.\n/// verified: 2026-09-16\nconst tool: String = \"1.0.0\"\n";
        let error = check_text(source, date(2026, 12, 16)).unwrap_err();
        assert!(error[0].starts_with("pkl/Tools.pkl:4:"), "{error:?}");

        let source = "module test.Tools\n/// A tool.\n\nconst tool: String = \"1.0.0\"\n";
        let error = check_text(source, date(2026, 12, 16)).unwrap_err();
        assert!(error[0].starts_with("pkl/Tools.pkl:4:"), "{error:?}");
    }

    #[test]
    fn a_constant_name_is_read_from_the_opening_line_only() {
        assert_eq!(const_name("const tool: String = \"x\""), Some("tool"));
        assert_eq!(
            const_name("const tool_2 : List<String> = List()"),
            Some("tool_2")
        );
        assert_eq!(const_name("local tool: String = \"x\""), None);
        assert_eq!(const_name("  const tool: String = \"x\""), None);
        assert_eq!(const_name("const : String = \"x\""), None);
        assert_eq!(const_name("const bad-name: String = \"x\""), None);
        assert_eq!(const_name("const tool = \"x\""), None);
    }
}
