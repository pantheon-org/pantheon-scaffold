//! Tests of `.github/scripts/check-docs-drift.sh`, which `ci.yml` runs on a pull request: a change to the source a page describes must
//! touch the page (`.agents/rules/docs.md`). The script judges only the pull request's own diff, `base...HEAD`, so drift that is already
//! on `main` never blocks a pull request. The map it reads is `.github/docs-map.txt`.

use scaffold_package_tests::pkg::root;
use scaffold_package_tests::repo::{commit_all, git, git_repo, isolate_git, put};
use std::path::Path;
use std::process::Command;

struct Run {
    code: i32,
    out: String,
}

/// Runs the script in `repo` against `base`, with the map at `.github/docs-map.txt` of that repository.
fn run(repo: &Path, base: &str, label: bool) -> Run {
    run_by(repo, base, label, None)
}

/// `run`, with the pull request's author passed as `PR_AUTHOR` when given.
fn run_by(repo: &Path, base: &str, label: bool, author: Option<&str>) -> Run {
    let mut cmd = Command::new("bash");
    cmd.arg(root().join(".github/scripts/check-docs-drift.sh"))
        .arg(base)
        .current_dir(repo)
        .env_remove("DOCS_NOT_NEEDED_LABEL")
        .env_remove("PR_AUTHOR");
    if label {
        cmd.env("DOCS_NOT_NEEDED_LABEL", "true");
    }
    if let Some(author) = author {
        cmd.env("PR_AUTHOR", author);
    }
    isolate_git(&mut cmd);
    let out = cmd.output().unwrap();
    Run {
        code: out.status.code().unwrap_or(-1),
        out: format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    }
}

const MAP: &str = "# a doc, then the source globs it describes\n\
docs/a.md src/a.rs src/deep/**/*.rs\n\
\n\
docs/b.md lib/*.rs\n";

/// `main` with the map, the two pages and some source; returns the repository and the base commit.
fn main_repo() -> (tempfile::TempDir, String) {
    let repo = git_repo(&[
        (".github/docs-map.txt", MAP),
        ("docs/a.md", "a\n"),
        ("docs/b.md", "b\n"),
        ("src/a.rs", "1\n"),
        ("src/deep/x/y/z.rs", "1\n"),
        ("lib/b.rs", "1\n"),
        ("lib/sub/c.rs", "1\n"),
        ("other.txt", "1\n"),
    ]);
    let base = git(repo.path(), &["rev-parse", "HEAD"]).trim().to_owned();
    (repo, base)
}

fn change(repo: &Path, files: &[(&str, &str)], message: &str) {
    for (rel, text) in files {
        put(repo, rel, text);
    }
    commit_all(repo, message);
}

#[test]
fn a_change_to_mapped_source_without_its_page_fails_and_names_both() {
    let (repo, base) = main_repo();
    change(repo.path(), &[("src/a.rs", "2\n")], "fix: a");
    let run = run(repo.path(), &base, false);
    assert_eq!(run.code, 1, "{}", run.out);
    assert!(run.out.contains("docs/a.md"), "{}", run.out);
    assert!(run.out.contains("src/a.rs"), "{}", run.out);
    assert!(run.out.contains("Docs-Not-Needed"), "{}", run.out);
}

#[test]
fn touching_the_page_in_the_same_pull_request_passes() {
    let (repo, base) = main_repo();
    change(repo.path(), &[("src/a.rs", "2\n")], "fix: a");
    change(repo.path(), &[("docs/a.md", "a, updated\n")], "docs: a");
    let run = run(repo.path(), &base, false);
    assert_eq!(run.code, 0, "{}", run.out);
}

#[test]
fn a_change_to_a_file_nothing_maps_passes() {
    let (repo, base) = main_repo();
    change(repo.path(), &[("other.txt", "2\n")], "chore: other");
    assert_eq!(run(repo.path(), &base, false).code, 0);
}

#[test]
fn each_page_is_judged_on_its_own() {
    let (repo, base) = main_repo();
    change(
        repo.path(),
        &[
            ("src/a.rs", "2\n"),
            ("lib/b.rs", "2\n"),
            ("docs/a.md", "a2\n"),
        ],
        "fix: both",
    );
    let run = run(repo.path(), &base, false);
    assert_eq!(run.code, 1, "{}", run.out);
    assert!(run.out.contains("docs/b.md"), "{}", run.out);
    assert!(
        !run.out.contains("docs/a.md"),
        "a.md was touched, so it is not named: {}",
        run.out
    );
}

#[test]
fn double_star_matches_any_depth_and_a_single_star_stops_at_a_slash() {
    let (repo, base) = main_repo();
    change(repo.path(), &[("src/deep/x/y/z.rs", "2\n")], "fix: deep");
    let run_deep = run(repo.path(), &base, false);
    assert_eq!(run_deep.code, 1, "** is recursive: {}", run_deep.out);
    let (repo, base) = main_repo();
    change(repo.path(), &[("lib/sub/c.rs", "2\n")], "fix: sub");
    let run_sub = run(repo.path(), &base, false);
    assert_eq!(
        run_sub.code, 0,
        "lib/*.rs does not reach lib/sub/c.rs: {}",
        run_sub.out
    );
    let (repo, base) = main_repo();
    change(repo.path(), &[("lib/b.rs", "2\n")], "fix: lib");
    assert_eq!(run(repo.path(), &base, false).code, 1);
}

#[test]
fn a_dot_in_a_glob_is_a_dot_and_not_any_character() {
    let (repo, base) = main_repo();
    change(repo.path(), &[("src/aXrs", "2\n")], "fix: lookalike");
    assert_eq!(run(repo.path(), &base, false).code, 0);
}

#[test]
fn a_mapped_page_that_does_not_exist_fails_instead_of_being_skipped() {
    let (repo, base) = main_repo();
    change(
        repo.path(),
        &[(".github/docs-map.txt", "docs/gone.md src/a.rs\n")],
        "chore: map",
    );
    let run = run(repo.path(), &base, false);
    assert_eq!(run.code, 1, "{}", run.out);
    assert!(run.out.contains("docs/gone.md"), "{}", run.out);
    assert!(run.out.contains("does not exist"), "{}", run.out);
}

#[test]
fn a_missing_page_fails_even_with_an_override() {
    let (repo, base) = main_repo();
    change(
        repo.path(),
        &[(".github/docs-map.txt", "docs/gone.md src/a.rs\n")],
        "chore: map\n\nDocs-Not-Needed: a rename",
    );
    assert_eq!(run(repo.path(), &base, false).code, 1);
    assert_eq!(run(repo.path(), &base, true).code, 1);
}

#[test]
fn a_trailer_with_a_reason_in_any_commit_opts_out() {
    let (repo, base) = main_repo();
    change(
        repo.path(),
        &[("src/a.rs", "2\n")],
        "refactor: a\n\nNothing visible changed.\n\nDocs-Not-Needed: a rename inside the module",
    );
    change(repo.path(), &[("other.txt", "2\n")], "chore: later commit");
    let run = run(repo.path(), &base, false);
    assert_eq!(run.code, 0, "{}", run.out);
    assert!(
        run.out.contains("a rename inside the module"),
        "{}",
        run.out
    );
}

#[test]
fn a_trailer_without_a_reason_does_not_opt_out() {
    let (repo, base) = main_repo();
    change(
        repo.path(),
        &[("src/a.rs", "2\n")],
        "refactor: a\n\nDocs-Not-Needed:   ",
    );
    let run = run(repo.path(), &base, false);
    assert_eq!(run.code, 1, "{}", run.out);
    assert!(run.out.contains("needs a reason"), "{}", run.out);
}

#[test]
fn the_words_in_a_sentence_are_not_a_trailer() {
    let (repo, base) = main_repo();
    change(
        repo.path(),
        &[("src/a.rs", "2\n")],
        "refactor: a\n\nI wrote Docs-Not-Needed: nothing here, in a sentence.",
    );
    assert_eq!(run(repo.path(), &base, false).code, 1);
}

#[test]
fn the_label_opts_out() {
    let (repo, base) = main_repo();
    change(repo.path(), &[("src/a.rs", "2\n")], "refactor: a");
    let run = run(repo.path(), &base, true);
    assert_eq!(run.code, 0, "{}", run.out);
    assert!(run.out.contains("label"), "{}", run.out);
}

#[test]
fn a_dependabot_pull_request_opts_out() {
    let (repo, base) = main_repo();
    change(repo.path(), &[("src/a.rs", "2\n")], "ci(deps): bump a");
    let run = run_by(repo.path(), &base, false, Some("dependabot[bot]"));
    assert_eq!(run.code, 0, "{}", run.out);
    assert!(run.out.contains("dependabot[bot]"), "{}", run.out);
    assert!(run.out.contains("docs/a.md"), "{}", run.out);
}

#[test]
fn a_renovate_pull_request_opts_out() {
    let (repo, base) = main_repo();
    change(repo.path(), &[("src/a.rs", "2\n")], "chore(deps): update a");
    let run = run_by(repo.path(), &base, false, Some("renovate[bot]"));
    assert_eq!(run.code, 0, "{}", run.out);
    assert!(run.out.contains("renovate[bot]"), "{}", run.out);
    assert!(run.out.contains("docs/a.md"), "{}", run.out);
}

#[test]
fn another_author_does_not_opt_out() {
    let (repo, base) = main_repo();
    change(repo.path(), &[("src/a.rs", "2\n")], "fix: a");
    let run = run_by(repo.path(), &base, false, Some("someone"));
    assert_eq!(run.code, 1, "{}", run.out);
}

#[test]
fn a_dependabot_pull_request_still_fails_on_a_broken_map() {
    let (repo, base) = main_repo();
    change(
        repo.path(),
        &[(".github/docs-map.txt", "docs/missing.md src/a.rs\n")],
        "ci(deps): bump a",
    );
    let run = run_by(repo.path(), &base, false, Some("dependabot[bot]"));
    assert_eq!(run.code, 1, "{}", run.out);
    assert!(run.out.contains("docs/missing.md"), "{}", run.out);
}

#[test]
fn a_page_that_was_already_stale_on_main_does_not_block_a_change_elsewhere() {
    let (repo, _) = main_repo();
    // Source changed on main with no page change: not this pull request's to fix, so the base is taken after it.
    change(repo.path(), &[("src/a.rs", "main moved\n")], "fix: on main");
    let base = git(repo.path(), &["rev-parse", "HEAD"]).trim().to_owned();
    change(repo.path(), &[("other.txt", "2\n")], "chore: other");
    assert_eq!(run(repo.path(), &base, false).code, 0);
}

#[test]
fn no_base_means_there_is_nothing_to_compare() {
    let (repo, _) = main_repo();
    assert_eq!(run(repo.path(), "", false).code, 0);
    let zeros = "0".repeat(40);
    assert_eq!(run(repo.path(), &zeros, false).code, 0);
}

#[test]
fn a_map_line_with_no_glob_is_an_error() {
    let (repo, base) = main_repo();
    change(
        repo.path(),
        &[(".github/docs-map.txt", "docs/a.md\n")],
        "chore: map",
    );
    let run = run(repo.path(), &base, false);
    assert_eq!(run.code, 1, "{}", run.out);
    assert!(run.out.contains("docs-map.txt"), "{}", run.out);
}

#[test]
fn the_repositorys_own_map_names_pages_that_exist() {
    // Against HEAD there is no diff, so this only reads the map and checks that every page in it is there.
    let head = git(&root(), &["rev-parse", "HEAD"]).trim().to_owned();
    let run = run(&root(), &head, false);
    assert_eq!(run.code, 0, "{}", run.out);
}
