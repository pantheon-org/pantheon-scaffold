//! Session notices. Several sessions work this project at once, in the main checkout and in worktrees, and a merge on
//! `main` can invalidate what another one is building on. This module sends those sessions the same short message: what
//! landed, what the reader must do, and what must not be duplicated.
//!
//! The sessions are read from `opencode session list --format json`, so the notice reaches the work that is still
//! running rather than a note a running session never reads. The message is framed here, not by the agent, so every
//! notice starts with the same "heads-up only" line and asks for no reply. A send never waits for the answer: the
//! session it reaches spends its own turn on it, not this command's.

use std::collections::HashSet;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::Value;

const USAGE: &str =
    "usage: scaffold-release notify --message-file <file> [--since <hours>] [--dry-run]";

/// How many archived sessions are read per API page.
const ARCHIVED_PAGE: usize = 200;

/// How long a session counts as live when `--since` is not given.
pub const DEFAULT_HOURS: u64 = 24;

/// The first line of every notice. The reader is told not to spend its allowance on an answer.
const PREAMBLE: &str =
    "Heads-up only, no action needed. Do not reply, and do not start work for this message.";

/// The last line of every notice: the one action a blocked reader should take.
const CLOSING: &str = "If this blocks you, rebase your branch onto origin/main and carry on; otherwise carry on as you were.";

/// One session `opencode session list` reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub id: String,
    pub title: String,
    /// The last activity, in milliseconds since the Unix epoch.
    pub updated: u64,
}

/// `notify` frames the body and mails it to every other session active in the window.
pub fn command(args: &[&str], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let options = match parse_args(args) {
        Ok(options) => options,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            return 2;
        }
    };
    dispatch(
        &options,
        &program(std::env::var("SCAFFOLD_OPENCODE").ok()),
        root,
        out,
        err,
    )
}

/// The work `command` does once the flags are read. The program is a parameter so a test points the same code at a
/// script that answers, without changing the environment every other test shares.
fn dispatch(
    options: &Options,
    program: &str,
    root: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let body = match read_message(root, &options.message) {
        Ok(body) => body,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            return 1;
        }
    };
    let sessions = match list(program, root) {
        Ok(sessions) => sessions,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            return 1;
        }
    };
    let sender = std::env::var("OPENCODE_SESSION_ID").ok();
    let targets = others(sessions, sender.as_deref(), options.hours, now_ms());
    let notice = frame(&body);

    if options.dry_run {
        let _ = writeln!(
            out,
            "would notify {}: {}",
            count(targets.len()),
            names(&targets)
        );
        let _ = writeln!(out);
        let _ = write!(out, "{notice}");
        return 0;
    }
    if targets.is_empty() {
        let _ = writeln!(
            out,
            "no other session was active in the last {}; nothing sent",
            hours(options.hours)
        );
        return 0;
    }

    let mut failures = Vec::new();
    for session in &targets {
        if let Err(message) = send(program, root, &session.id, &notice) {
            failures.push(message);
        }
    }
    if !failures.is_empty() {
        for message in &failures {
            let _ = writeln!(err, "{message}");
        }
        return 1;
    }
    let _ = writeln!(
        out,
        "notified {}: {}",
        count(targets.len()),
        names(&targets)
    );
    0
}

#[derive(Debug)]
struct Options {
    message: String,
    hours: u64,
    dry_run: bool,
}

/// Splits the flags of `notify`. `--message-file` is the only required one.
fn parse_args(args: &[&str]) -> Result<Options, String> {
    let mut message: Option<String> = None;
    let mut hours = DEFAULT_HOURS;
    let mut dry_run = false;
    let mut rest = args.iter();
    while let Some(argument) = rest.next() {
        match *argument {
            "--dry-run" => dry_run = true,
            "--message-file" => match rest.next() {
                Some(file) => message = Some((*file).to_owned()),
                None => return Err(format!("--message-file needs a file\n{USAGE}")),
            },
            "--since" => match rest.next() {
                Some(value) => match value.parse::<u64>() {
                    Ok(parsed) if parsed > 0 => hours = parsed,
                    _ => {
                        return Err(format!(
                            "--since needs a positive number of hours, not {value:?}\n{USAGE}"
                        ));
                    }
                },
                None => return Err(format!("--since needs a positive number of hours\n{USAGE}")),
            },
            other => return Err(format!("unknown argument {other:?}\n{USAGE}")),
        }
    }
    match message {
        Some(message) => Ok(Options {
            message,
            hours,
            dry_run,
        }),
        None => Err(format!("--message-file is required\n{USAGE}")),
    }
}

/// The body to send, from the file the caller wrote. An empty body is refused: it would reach another session as a
/// message that says nothing.
fn read_message(root: &Path, source: &str) -> Result<String, String> {
    let path = if Path::new(source).is_absolute() {
        Path::new(source).to_path_buf()
    } else {
        root.join(source)
    };
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let body = text.trim();
    if body.is_empty() {
        return Err(format!("{}: the message is empty", path.display()));
    }
    Ok(body.to_owned())
}

/// The program that lists and messages the sessions: `opencode`, unless `SCAFFOLD_OPENCODE` names another, as a test
/// does when it points the command at a script that answers instead.
fn program(configured: Option<String>) -> String {
    configured
        .filter(|program| !program.is_empty())
        .unwrap_or_else(|| "opencode".to_owned())
}

/// The sessions of this project that are not archived: the CLI list, minus the IDs `/api/session?archived=true`
/// reports. `opencode session list` still includes archived sessions and does not say which they are.
fn list(program: &str, root: &Path) -> Result<Vec<Session>, String> {
    let sessions = list_sessions(program, root)?;
    let archived = archived_ids(program, root)?;
    Ok(sessions
        .into_iter()
        .filter(|session| !archived.contains(&session.id))
        .collect())
}

/// Runs `opencode session list` and reads what it prints.
fn list_sessions(program: &str, root: &Path) -> Result<Vec<Session>, String> {
    let output = Command::new(program)
        .args(["session", "list", "--format", "json"])
        .current_dir(root)
        .output()
        .map_err(|e| {
            format!(
                "{program} session list: {e}\nInstall the OpenCode CLI, or send the notice by hand"
            )
        })?;
    if !output.status.success() {
        return Err(format!(
            "{program} session list: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    parse_sessions(&String::from_utf8_lossy(&output.stdout))
}

/// Reads the archived session IDs from the API, following `cursor.next` across pages.
fn archived_ids(program: &str, root: &Path) -> Result<HashSet<String>, String> {
    let mut ids = HashSet::new();
    let mut cursor: Option<String> = None;
    loop {
        let path = match cursor.as_deref() {
            Some(cursor) => {
                format!("/api/session?archived=true&limit={ARCHIVED_PAGE}&cursor={cursor}")
            }
            None => format!("/api/session?archived=true&limit={ARCHIVED_PAGE}"),
        };
        let output = Command::new(program)
            .args(["api", "get", &path])
            .current_dir(root)
            .output()
            .map_err(|e| {
                format!(
                    "{program} api get {path}: {e}\nInstall the OpenCode CLI, or send the notice by hand"
                )
            })?;
        if !output.status.success() {
            return Err(format!(
                "{program} api get {path}: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        let (page, next) = parse_archived(&String::from_utf8_lossy(&output.stdout))?;
        ids.extend(page);
        match next {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }
    Ok(ids)
}

/// Reads one page of `GET /api/session?archived=true`: its session IDs and the cursor to the next page, if any.
fn parse_archived(text: &str) -> Result<(Vec<String>, Option<String>), String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
    let data = value
        .get("data")
        .and_then(Value::as_array)
        .ok_or("expected the JSON object `opencode api get /api/session?archived=true` prints")?;
    let mut ids = Vec::with_capacity(data.len());
    for entry in data {
        ids.push(
            entry
                .get("id")
                .and_then(Value::as_str)
                .ok_or("an archived session has no string `id`")?
                .to_owned(),
        );
    }
    let next = value
        .get("cursor")
        .and_then(|cursor| cursor.get("next"))
        .and_then(Value::as_str)
        .filter(|next| !next.is_empty())
        .map(str::to_owned);
    Ok((ids, next))
}

/// Turns the payload into sessions. A session with no `updated` counts as never active, so it is not mailed.
fn parse_sessions(text: &str) -> Result<Vec<Session>, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
    let array = value
        .as_array()
        .ok_or("expected the JSON array `opencode session list --format json` prints")?;
    let mut sessions = Vec::new();
    for entry in array {
        sessions.push(Session {
            id: entry
                .get("id")
                .and_then(Value::as_str)
                .ok_or("a session has no string `id`")?
                .to_owned(),
            title: entry
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            updated: entry
                .get("updated")
                .and_then(Value::as_u64)
                .unwrap_or_default(),
        });
    }
    Ok(sessions)
}

/// The sessions to mail: not the caller, and active within the window. A session updated exactly on the boundary is
/// kept, because the window is written as a duration, not a set of whole hours.
fn others(sessions: Vec<Session>, sender: Option<&str>, hours: u64, now: u64) -> Vec<Session> {
    let window = hours.saturating_mul(3_600_000);
    sessions
        .into_iter()
        .filter(|session| Some(session.id.as_str()) != sender)
        .filter(|session| now.saturating_sub(session.updated) <= window)
        .collect()
}

/// The message the other session reads: the frame, then the body, then the one action a blocked reader takes.
fn frame(body: &str) -> String {
    format!("{PREAMBLE}\n\n{}\n\n{CLOSING}\n", body.trim())
}

/// Mails one notice without waiting for the answer. A session that is running receives it after its current turn.
fn send(program: &str, root: &Path, id: &str, notice: &str) -> Result<(), String> {
    Command::new(program)
        .args(["run", "--session", id, notice])
        .current_dir(root)
        .env_remove("OPENCODE_SESSION_ID")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("{id}: {e}"))
}

/// The milliseconds-since-epoch clock the window is measured against. The only clock read in this module, and only
/// when a notice is sent.
#[expect(
    clippy::cast_possible_truncation,
    reason = "milliseconds since 1970 fit in a u64 for another 500 million years"
)]
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or_default()
}

/// The sessions of a notice, by title, so the output names who was reached rather than only how many.
fn names(sessions: &[Session]) -> String {
    if sessions.is_empty() {
        return "no session".to_owned();
    }
    sessions
        .iter()
        .map(|session| {
            if session.title.is_empty() {
                session.id.clone()
            } else {
                format!("{} ({})", session.title, session.id)
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn count(count: usize) -> String {
    format!("{count} session{}", if count == 1 { "" } else { "s" })
}

fn hours(hours: u64) -> String {
    format!("{hours} h")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: &str, title: &str, updated: u64) -> Session {
        Session {
            id: id.to_owned(),
            title: title.to_owned(),
            updated,
        }
    }

    #[test]
    fn the_window_keeps_the_boundary_and_drops_what_is_older() {
        let now = 10_000_000_000_000;
        let window = DEFAULT_HOURS * 3_600_000;
        let kept = others(
            vec![
                session("ses_new", "new", now),
                session("ses_edge", "edge", now - window),
                session("ses_old", "old", now - window - 1),
            ],
            None,
            DEFAULT_HOURS,
            now,
        );
        let ids: Vec<&str> = kept.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["ses_new", "ses_edge"]);
    }

    #[test]
    fn the_caller_is_not_mailed() {
        let now = 10_000_000_000_000;
        let kept = others(
            vec![
                session("ses_me", "this one", now),
                session("ses_other", "another", now),
            ],
            Some("ses_me"),
            DEFAULT_HOURS,
            now,
        );
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert_eq!(kept[0].id, "ses_other");
    }

    #[test]
    fn a_notice_is_framed_and_trimmed() {
        let notice = frame("\n  PR #1 merged as abc123.\n\n");
        assert!(notice.starts_with(
            "Heads-up only, no action needed. Do not reply, and do not start work for this message."
        ));
        assert!(
            notice.contains("\n\nPR #1 merged as abc123.\n\n"),
            "{notice}"
        );
        assert!(notice.ends_with(&format!("{CLOSING}\n")), "{notice}");
        assert!(!notice.contains("\n\n\n"), "{notice}");
    }

    #[test]
    fn the_payload_is_read_as_opencode_prints_it() {
        let payload = r#"[
          {"id":"ses_a","title":"a session","updated":1797218543440,"created":1797216795213,"projectId":"p","directory":"/d"}
        ]"#;
        assert_eq!(
            parse_sessions(payload).unwrap(),
            [Session {
                id: "ses_a".to_owned(),
                title: "a session".to_owned(),
                updated: 1_797_218_543_440,
            }]
        );
    }

    #[test]
    fn a_session_with_no_title_or_update_is_still_read() {
        let sessions = parse_sessions(r#"[{"id":"ses_a"}]"#).unwrap();
        assert_eq!(sessions[0].title, "");
        assert_eq!(sessions[0].updated, 0);
        assert_eq!(names(&sessions), "ses_a");
    }

    #[test]
    fn a_payload_that_is_not_a_session_list_is_refused() {
        assert!(parse_sessions("{}").unwrap_err().contains("JSON array"));
        assert!(parse_sessions("not json").unwrap_err().contains("not JSON"));
        assert!(
            parse_sessions(r#"[{"title":"no id"}]"#)
                .unwrap_err()
                .contains("id")
        );
    }

    #[test]
    fn an_archived_page_yields_its_ids_and_the_next_cursor() {
        let page = r#"{"data":[{"id":"ses_a","time":{"archived":1}},{"id":"ses_b"}],"cursor":{"next":"abc"}}"#;
        assert_eq!(
            parse_archived(page).unwrap(),
            (
                vec!["ses_a".to_owned(), "ses_b".to_owned()],
                Some("abc".to_owned())
            )
        );
    }

    #[test]
    fn the_last_archived_page_has_no_next_cursor() {
        assert_eq!(
            parse_archived(r#"{"data":[],"cursor":{}}"#).unwrap(),
            (vec![], None)
        );
        assert_eq!(
            parse_archived(r#"{"data":[{"id":"ses_a"}]}"#).unwrap(),
            (vec!["ses_a".to_owned()], None)
        );
    }

    #[test]
    fn a_broken_archived_page_is_refused() {
        assert!(parse_archived("not json").unwrap_err().contains("not JSON"));
        assert!(
            parse_archived("{}")
                .unwrap_err()
                .contains("/api/session?archived=true")
        );
        assert!(
            parse_archived(r#"{"data":[{"title":"no id"}]}"#)
                .unwrap_err()
                .contains("id")
        );
    }

    #[test]
    fn the_program_is_opencode_unless_the_environment_names_another() {
        assert_eq!(program(None), "opencode");
        assert_eq!(program(Some(String::new())), "opencode");
        assert_eq!(program(Some("fake".to_owned())), "fake");
    }

    #[test]
    fn a_send_that_cannot_start_names_the_session() {
        let error = send("/nonexistent/opencode", Path::new("/"), "ses_a", "notice").unwrap_err();
        assert!(error.starts_with("ses_a: "), "{error}");
    }

    #[test]
    fn names_and_counts_read_as_one_line() {
        let one = vec![session("ses_a", "first", 0)];
        assert_eq!(count(one.len()), "1 session");
        assert_eq!(count(0), "0 sessions");
        assert_eq!(names(&one), "first (ses_a)");
        assert_eq!(
            names(&[session("ses_a", "first", 0), session("ses_b", "second", 0)]),
            "first (ses_a), second (ses_b)"
        );
        assert_eq!(names(&[]), "no session");
        assert_eq!(hours(24), "24 h");
    }

    #[test]
    fn the_message_defaults_to_a_day_and_takes_its_flags_in_any_order() {
        let options = parse_args(&["--message-file", "note.md"]).unwrap();
        assert_eq!(options.message, "note.md");
        assert_eq!(options.hours, DEFAULT_HOURS);
        assert!(!options.dry_run);

        let options =
            parse_args(&["--dry-run", "--since", "2", "--message-file", "note.md"]).unwrap();
        assert_eq!(options.hours, 2);
        assert!(options.dry_run);
    }

    #[test]
    fn a_missing_file_or_a_bad_hour_count_is_usage() {
        assert!(
            parse_args(&[])
                .unwrap_err()
                .contains("--message-file is required")
        );
        assert!(
            parse_args(&["--message-file"])
                .unwrap_err()
                .contains("--message-file needs a file")
        );
        assert!(
            parse_args(&["--message-file", "n", "--since"])
                .unwrap_err()
                .contains("--since needs a positive number")
        );
        assert!(
            parse_args(&["--message-file", "n", "--since", "0"])
                .unwrap_err()
                .contains("not \"0\"")
        );
        assert!(
            parse_args(&["--message-file", "n", "--since", "many"])
                .unwrap_err()
                .contains("not \"many\"")
        );
        assert!(
            parse_args(&["--message-file", "n", "--nope"])
                .unwrap_err()
                .contains("unknown argument")
        );
    }

    #[test]
    fn an_empty_or_missing_message_file_is_a_refusal() {
        let dir = tempfile::tempdir().unwrap();
        let missing = read_message(dir.path(), "nope.md").unwrap_err();
        assert!(missing.contains("nope.md"), "{missing}");

        std::fs::write(dir.path().join("blank.md"), " \n\n").unwrap();
        let blank = read_message(dir.path(), "blank.md").unwrap_err();
        assert!(blank.contains("the message is empty"), "{blank}");
    }

    #[test]
    fn a_message_file_is_read_from_the_project_or_from_an_absolute_path() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("note.md"), "PR #1 merged.\n").unwrap();
        assert_eq!(
            read_message(dir.path(), "note.md").unwrap(),
            "PR #1 merged."
        );
        let absolute = dir.path().join("note.md");
        assert_eq!(
            read_message(Path::new("/"), absolute.to_str().unwrap()).unwrap(),
            "PR #1 merged."
        );
    }

    #[test]
    fn an_opencode_that_fails_is_an_error_carrying_its_stderr() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("opencode");
        std::fs::write(&program, "#!/bin/sh\nprintf 'boom\\n' >&2\nexit 1\n").unwrap();
        crate::testutil::settle(&program);
        let error = list(&program.display().to_string(), dir.path()).unwrap_err();
        assert!(error.contains("boom"), "{error}");
        assert!(error.contains("session list"), "{error}");
    }

    #[test]
    fn a_program_that_is_not_there_names_the_command_and_the_way_out() {
        let error = list("/nonexistent/opencode", Path::new("/")).unwrap_err();
        assert!(
            error.starts_with("/nonexistent/opencode session list:"),
            "{error}"
        );
        assert!(error.contains("send the notice by hand"), "{error}");
    }

    #[test]
    fn a_notice_is_mailed_to_each_session_and_the_exit_code_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("opencode");
        std::fs::write(
            &program,
            "#!/bin/sh\ncase \"$1\" in\n  session) printf '[{\"id\":\"ses_a\",\"title\":\"first\",\"updated\":9000000000000},{\"id\":\"ses_b\",\"title\":\"second\",\"updated\":9000000000000}]' ;;\n  api) printf '{\"data\":[],\"cursor\":{}}' ;;\n  run) shift; printf '%s\\n' \"$2\" >> \"$(dirname \"$0\")/sent\" ;;\nesac\n",
        )
        .unwrap();
        crate::testutil::settle(&program);
        std::fs::write(dir.path().join("note.md"), "PR #1 merged as abc123.\n").unwrap();

        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = dispatch(
            &Options {
                message: "note.md".to_owned(),
                hours: DEFAULT_HOURS,
                dry_run: false,
            },
            &program.display().to_string(),
            dir.path(),
            &mut out,
            &mut err,
        );
        let out = String::from_utf8(out).unwrap();
        assert_eq!((code, String::from_utf8(err).unwrap()), (0, String::new()));
        assert_eq!(out, "notified 2 sessions: first (ses_a), second (ses_b)\n");
    }
}
