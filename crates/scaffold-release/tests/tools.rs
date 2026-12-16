//! The freshness check of the hand-pinned values in `pkl/Tools.pkl`, run the way CI runs it. The last test is the
//! gate: the file committed in this repository must pass the check.

use std::path::Path;

fn repo_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn today() -> String {
    let date = time::OffsetDateTime::now_utc().date();
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

fn project(text: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("pkl")).unwrap();
    std::fs::write(dir.path().join("pkl/Tools.pkl"), text).unwrap();
    dir
}

fn run(root: &Path, args: &[&str]) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = scaffold_release::run(&args, root, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn tools(verified: &str) -> String {
    format!(
        "module test.Tools\n\n/// actionlint.\n/// verified: {verified}\nconst actionlint: String = \"1.7.12\"\n"
    )
}

#[test]
fn check_passes_when_a_verified_date_is_within_ninety_days() {
    let dir = project(&tools(&today()));
    let (code, out, err) = run(dir.path(), &["tools", "check"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("1 pinned value"), "{out}");
    assert!(out.contains("within 90 days"), "{out}");
}

#[test]
fn check_counts_every_pinned_value() {
    let text = format!(
        "{}\n/// zizmor.\n/// verified: {}\nconst zizmor: String = \"1.32.0\"\n",
        tools(&today()),
        today()
    );
    let dir = project(&text);
    let (code, out, err) = run(dir.path(), &["tools", "check"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("2 pinned values"), "{out}");
}

#[test]
fn check_fails_when_a_verified_date_is_older_than_ninety_days() {
    let dir = project(&tools("2000-01-01"));
    let (code, out, err) = run(dir.path(), &["tools", "check"]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.contains("const actionlint"), "{err}");
    assert!(err.contains("2000-01-01"), "{err}");
    assert!(err.contains("older than 90 days"), "{err}");
}

#[test]
fn check_accepts_unpinned_configuration_constants() {
    let dir = project(
        "module test.Tools\n\n/// Settings.\n/// unpinned: configuration constant, not a tool pin\nconst minimumReleaseAge: String = \"7d\"\n",
    );
    let (code, out, err) = run(dir.path(), &["tools", "check"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("0 pinned values"), "{out}");
}

#[test]
fn check_fails_when_a_constant_has_no_verified_or_unpinned_marker() {
    let dir = project("module test.Tools\n\nconst actionlint: String = \"1.7.12\"\n");
    let (code, _, err) = run(dir.path(), &["tools", "check"]);
    assert_eq!(code, 1);
    assert!(err.contains("const actionlint"), "{err}");
    assert!(
        err.contains("neither `verified: YYYY-MM-DD` nor `unpinned: <reason>`"),
        "{err}"
    );
}

#[test]
fn check_fails_on_an_invalid_date_and_a_future_date() {
    let dir = project(&tools("2026-02-30"));
    let (code, _, err) = run(dir.path(), &["tools", "check"]);
    assert_eq!(code, 1);
    assert!(err.contains("2026-02-30"), "{err}");
    assert!(err.contains("expected a real YYYY-MM-DD date"), "{err}");

    let dir = project(&tools("2999-01-01"));
    let (code, _, err) = run(dir.path(), &["tools", "check"]);
    assert_eq!(code, 1);
    assert!(err.contains("in the future"), "{err}");
}

#[test]
fn tools_without_an_action_is_a_usage_error() {
    let dir = project(&tools(&today()));
    let (code, out, err) = run(dir.path(), &["tools"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.contains("Usage: scaffold-release tools"), "{err}");
}

/// The gate: the file committed here has a fresh verified date on every pinned value.
#[test]
fn this_repositorys_tools_pass_the_check() {
    let (code, out, err) = run(&repo_root(), &["tools", "check"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("ok:"), "{out}");
}
