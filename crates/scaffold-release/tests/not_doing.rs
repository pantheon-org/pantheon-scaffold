//! The not-doing record, run the way the repository does: a checkout with `docs/not-doing.yaml`, its schema, and the
//! rendered page. The last test is the gate: the page committed in this repository must match its source.

use std::path::Path;

fn repo_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn entry(id: &str, decided: &str, review_by: &str) -> String {
    entry_at(id, decided, review_by, "https://example.com/1")
}

fn entry_at(id: &str, decided: &str, review_by: &str, url: &str) -> String {
    format!(
        "  - id: {id}\n    what: a decision worth writing down\n    why: a reason long enough to pass the minimum\n    decided: \"{decided}\"\n    status: active\n    reopen_if: something specific would reopen it\n    decided_in:\n      text: \"#1\"\n      url: {url}\n    review_by: \"{review_by}\"\n"
    )
}

fn source(entries: &str) -> String {
    format!("version: 1\nentries:\n{entries}")
}

/// A checkout with the real schema and the given source.
fn project(yaml: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("docs")).unwrap();
    std::fs::write(dir.path().join("docs/not-doing.yaml"), yaml).unwrap();
    let schema = std::fs::read_to_string(repo_root().join("docs/not-doing.schema.json")).unwrap();
    std::fs::write(dir.path().join("docs/not-doing.schema.json"), schema).unwrap();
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

#[test]
fn render_writes_the_page_and_check_then_passes() {
    let dir = project(&source(&entry("a-decision", "2026-12-04", "2099-01-01")));
    let (code, out, err) = run(dir.path(), &["not-doing", "render"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("1 entry"), "{out}");

    let page = std::fs::read_to_string(dir.path().join("docs/not-doing.md")).unwrap();
    assert!(page.starts_with("# Not doing\n"), "{page}");
    assert!(page.contains("a decision worth writing down"), "{page}");
    assert!(page.contains("[#1](https://example.com/1)"), "{page}");

    let (code, out, err) = run(dir.path(), &["not-doing", "check"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("up to date"), "{out}");
}

#[test]
fn editing_the_source_without_rendering_fails_check() {
    let dir = project(&source(&entry("a-decision", "2026-12-04", "2099-01-01")));
    run(dir.path(), &["not-doing", "render"]);
    std::fs::write(
        dir.path().join("docs/not-doing.yaml"),
        source(&format!(
            "{}{}",
            entry("a-decision", "2026-12-04", "2099-01-01"),
            entry("another", "2026-12-04", "2099-01-01")
        )),
    )
    .unwrap();

    let (code, out, err) = run(dir.path(), &["not-doing", "check"]);
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert!(err.contains("is not what"), "{err}");
    assert!(err.contains("not-doing render"), "{err}");
}

#[test]
fn an_invalid_entry_is_refused_with_its_path() {
    let dir = project("version: 1\nentries:\n  - id: no-reason\n    what: a decision\n");
    let (code, _, err) = run(dir.path(), &["not-doing", "render"]);
    assert_eq!(code, 1);
    assert!(err.contains("#/entries/0"), "{err}");
    assert!(!dir.path().join("docs/not-doing.md").exists());
}

#[test]
fn a_duplicate_id_is_refused() {
    let dir = project(&source(&format!(
        "{}{}",
        entry("same", "2026-12-04", "2099-01-01"),
        entry("same", "2026-12-04", "2099-01-01")
    )));
    let (code, _, err) = run(dir.path(), &["not-doing", "render"]);
    assert_eq!(code, 1);
    assert!(err.contains("duplicate id"), "{err}");
}

#[test]
fn an_impossible_calendar_date_is_refused() {
    let dir = project(&source(&entry("a-decision", "2026-13-04", "2099-01-01")));
    let (code, _, err) = run(dir.path(), &["not-doing", "render"]);
    assert_eq!(code, 1);
    assert!(err.contains("not a real date"), "{err}");
}

#[test]
fn due_lists_only_the_entries_past_their_review_date() {
    let dir = project(&source(&format!(
        "{}{}",
        entry("overdue", "2026-12-04", "2020-01-01"),
        entry("current", "2026-12-04", "2099-01-01")
    )));
    let (code, out, err) = run(dir.path(), &["not-doing", "due"]);
    assert_eq!(code, 1);
    assert!(out.contains("overdue"), "{out}");
    assert!(!out.contains("current"), "{out}");
    assert!(err.contains("past review"), "{err}");

    let dir = project(&source(&entry("current", "2026-12-04", "2099-01-01")));
    let (code, out, _) = run(dir.path(), &["not-doing", "due"]);
    assert_eq!(code, 0);
    assert!(out.contains("nothing is due"), "{out}");
}

#[test]
fn check_warns_about_an_overdue_entry_but_still_passes() {
    let dir = project(&source(&entry("overdue", "2026-12-04", "2020-01-01")));
    run(dir.path(), &["not-doing", "render"]);

    let (code, out, err) = run(dir.path(), &["not-doing", "check"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("up to date"), "{out}");
    assert!(err.contains("past review"), "{err}");
    assert!(err.contains("overdue"), "{err}");
}

#[test]
fn an_http_link_is_a_link_not_a_path() {
    let dir = project(&source(&entry_at(
        "a-decision",
        "2026-12-04",
        "2099-01-01",
        "http://example.com/1",
    )));
    let (code, _, err) = run(dir.path(), &["not-doing", "render"]);
    assert_eq!(code, 0, "{err}");
}

#[test]
fn a_repository_path_must_exist() {
    let dir = project(&source(&entry_at(
        "a-decision",
        "2026-12-04",
        "2099-01-01",
        "docs/agent-skills.md",
    )));
    std::fs::write(dir.path().join("docs/agent-skills.md"), "# Agent skills\n").unwrap();
    let (code, _, err) = run(dir.path(), &["not-doing", "render"]);
    assert_eq!(code, 0, "{err}");

    let dir = project(&source(&entry_at(
        "a-decision",
        "2026-12-04",
        "2099-01-01",
        "docs/missing.md",
    )));
    let (code, _, err) = run(dir.path(), &["not-doing", "render"]);
    assert_eq!(code, 1);
    assert!(err.contains("does not exist"), "{err}");
}

#[test]
fn no_action_is_a_usage_error() {
    let dir = project(&source(&entry("a-decision", "2026-12-04", "2099-01-01")));
    let (code, _, err) = run(dir.path(), &["not-doing"]);
    assert_eq!(code, 2);
    assert!(err.contains("usage: scaffold-release not-doing"), "{err}");
}

/// The gate: the page committed here is what its source renders. A change to the YAML without a render fails this test
/// in `Build, test, lint`, which runs on every pull request.
#[test]
fn this_repositorys_page_is_what_its_source_renders() {
    let (code, out, err) = run(&repo_root(), &["not-doing", "check"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("up to date"), "{out}");
}
