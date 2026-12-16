//! The notify command, run the way the rule runs it: against a program that answers for `opencode`, with the caller's
//! session named by `OPENCODE_SESSION_ID`. What is checked is the selection, the message another session would read and
//! the exit codes, not the real CLI.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Answers `session list` and `api get /api/session?archived=true` with the payloads written beside it, and records each
/// `run` as a file named after its session: the notice is what that session would have read.
const FAKE: &str = r#"#!/bin/sh
case "$1" in
  session) cat "$(dirname "$0")/sessions.json" ;;
  api) cat "$(dirname "$0")/archived.json" ;;
  run) shift; printf '%s' "$3" > "$(dirname "$0")/sent-$2" ;;
esac
"#;

/// Fails the way a broken CLI does, so the refusal is reachable.
const BROKEN: &str = r#"#!/bin/sh
printf 'boom\n' >&2
exit 1
"#;

/// Lists the sessions, then fails to report which are archived.
const BROKEN_ARCHIVE: &str = r#"#!/bin/sh
case "$1" in
  session) cat "$(dirname "$0")/sessions.json" ;;
  api) printf 'api boom\n' >&2; exit 1 ;;
esac
"#;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis()
        .try_into()
        .unwrap()
}

fn payload(sessions: &[(&str, &str, u64)]) -> String {
    let entries: Vec<String> = sessions
        .iter()
        .map(|(id, title, updated)| {
            format!(r#"{{"id":"{id}","title":"{title}","updated":{updated}}}"#)
        })
        .collect();
    format!("[{}]", entries.join(","))
}

/// A checkout with the payload, the note and the fake program. No session is archived unless the test says so.
fn project(sessions: &[(&str, &str, u64)]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("sessions.json"), payload(sessions)).unwrap();
    std::fs::write(
        dir.path().join("archived.json"),
        r#"{"data":[],"cursor":{}}"#,
    )
    .unwrap();
    std::fs::write(
        dir.path().join("note.md"),
        "PR #1 merged as abc123; rebase onto origin/main if you were building on it.\n",
    )
    .unwrap();
    let program = dir.path().join("opencode");
    std::fs::write(&program, FAKE).unwrap();
    common::settle(&program);
    (dir, program)
}

fn run(root: &Path, program: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_scaffold-release"))
        .arg("notify")
        .args(args)
        .current_dir(root)
        .env("SCAFFOLD_OPENCODE", program)
        .env("OPENCODE_SESSION_ID", "ses_me")
        .output()
        .unwrap();
    (
        output.status.code(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// Waits for a detached send to land, then returns the notice it wrote.
fn sent(path: &Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(text) = std::fs::read_to_string(path)
            && text.contains("carry on as you were.")
        {
            return text;
        }
        assert!(
            Instant::now() < deadline,
            "{} was not written within five seconds",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_dry_run_names_the_live_sessions_and_sends_nothing() {
    let now = now_ms();
    let (dir, program) = project(&[
        ("ses_me", "this one", now),
        ("ses_a", "first", now - 60_000),
        ("ses_b", "second", now - 3_600_000),
        ("ses_old", "stale", now - 48 * 3_600_000),
    ]);
    let (code, out, err) = run(
        dir.path(),
        &program,
        &["--message-file", "note.md", "--dry-run"],
    );
    assert_eq!((code, err.as_str()), (Some(0), ""));
    assert!(
        out.starts_with("would notify 2 sessions: first (ses_a), second (ses_b)"),
        "{out}"
    );
    assert!(out.contains("PR #1 merged as abc123"), "{out}");
    assert!(!out.contains("stale"), "{out}");
    assert!(!dir.path().join("sent-ses_a").exists(), "the dry run sent");
}

#[test]
fn a_notice_reaches_every_live_session_but_not_the_caller() {
    let now = now_ms();
    let (dir, program) = project(&[
        ("ses_me", "this one", now),
        ("ses_a", "first", now - 60_000),
        ("ses_b", "second", now - 3_600_000),
        ("ses_old", "stale", now - 48 * 3_600_000),
    ]);
    let (code, out, err) = run(dir.path(), &program, &["--message-file", "note.md"]);
    assert_eq!((code, err.as_str()), (Some(0), ""));
    assert_eq!(out, "notified 2 sessions: first (ses_a), second (ses_b)\n");

    let notice = sent(&dir.path().join("sent-ses_a"));
    assert!(
        notice.starts_with(
            "Heads-up only, no action needed. Do not reply, and do not start work for this message."
        ),
        "{notice}"
    );
    assert!(notice.contains("\n\nPR #1 merged as abc123;"), "{notice}");
    assert!(notice.ends_with("carry on as you were.\n"), "{notice}");
    sent(&dir.path().join("sent-ses_b"));
    assert!(
        !dir.path().join("sent-ses_me").exists(),
        "the caller was mailed"
    );
    assert!(
        !dir.path().join("sent-ses_old").exists(),
        "a stale session was mailed"
    );
}

#[test]
fn an_archived_session_is_not_notified() {
    let now = now_ms();
    let (dir, program) = project(&[
        ("ses_me", "this one", now),
        ("ses_live", "first", now - 60_000),
        ("ses_archived", "archived", now - 3_600_000),
    ]);
    std::fs::write(
        dir.path().join("archived.json"),
        r#"{"data":[{"id":"ses_archived"}],"cursor":{}}"#,
    )
    .unwrap();
    let (code, out, err) = run(
        dir.path(),
        &program,
        &["--message-file", "note.md", "--dry-run"],
    );
    assert_eq!((code, err.as_str()), (Some(0), ""));
    assert!(
        out.starts_with("would notify 1 session: first (ses_live)"),
        "{out}"
    );
    assert!(!out.contains("archived"), "{out}");
}

#[test]
fn since_narrows_the_window_to_one_session() {
    let now = now_ms();
    let (dir, program) = project(&[
        ("ses_a", "first", now - 30 * 60_000),
        ("ses_b", "second", now - 2 * 3_600_000),
    ]);
    let (code, out, err) = run(
        dir.path(),
        &program,
        &["--message-file", "note.md", "--since", "1", "--dry-run"],
    );
    assert_eq!((code, err.as_str()), (Some(0), ""));
    assert!(
        out.starts_with("would notify 1 session: first (ses_a)"),
        "{out}"
    );
}

#[test]
fn no_live_session_is_not_a_failure() {
    let now = now_ms();
    let (dir, program) = project(&[
        ("ses_me", "this one", now),
        ("ses_old", "stale", now - 48 * 3_600_000),
    ]);
    let (code, out, err) = run(dir.path(), &program, &["--message-file", "note.md"]);
    assert_eq!((code, err.as_str()), (Some(0), ""));
    assert_eq!(
        out,
        "no other session was active in the last 24 h; nothing sent\n"
    );
}

#[test]
fn a_listing_that_fails_is_a_refusal_carrying_the_reason() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("note.md"), "PR #1 merged.\n").unwrap();
    let program = dir.path().join("opencode");
    std::fs::write(&program, BROKEN).unwrap();
    common::settle(&program);

    let (code, out, err) = run(dir.path(), &program, &["--message-file", "note.md"]);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert!(err.contains("session list: boom"), "{err}");
}

#[test]
fn an_archived_listing_that_fails_is_a_refusal_carrying_the_reason() {
    let now = now_ms();
    let (dir, _) = project(&[("ses_a", "first", now)]);
    let program = dir.path().join("opencode");
    std::fs::write(&program, BROKEN_ARCHIVE).unwrap();
    common::settle(&program);

    let (code, out, err) = run(dir.path(), &program, &["--message-file", "note.md"]);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert!(err.contains("api get"), "{err}");
    assert!(err.contains("api boom"), "{err}");
}

#[test]
fn a_missing_message_file_is_a_refusal_not_a_usage_error() {
    let (dir, program) = project(&[]);
    let (code, out, err) = run(dir.path(), &program, &["--message-file", "nope.md"]);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert!(err.contains("nope.md"), "{err}");
}

#[test]
fn an_unknown_flag_is_usage() {
    let (dir, program) = project(&[]);
    let (code, out, err) = run(dir.path(), &program, &["--nope"]);
    assert_eq!((code, out.as_str()), (Some(2), ""));
    assert!(err.contains("unexpected argument '--nope' found"), "{err}");
}
