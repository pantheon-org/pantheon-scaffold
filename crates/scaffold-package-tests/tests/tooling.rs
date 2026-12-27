//! Ported from `runner/test/tooling.test.ts`: the tooling files the package renders for a repository, against the pinned upstream files.

use scaffold_package_tests::parse_toml;
use scaffold_package_tests::pkg::{
    content, file, git_blob_sha, mode, paths, render, ungrouped, upstream_json,
};
use serde_json::Value;
use std::sync::LazyLock;

static CONTRACT: LazyLock<Value> = LazyLock::new(|| render("tooling"));
static PINNED: LazyLock<Value> = LazyLock::new(|| upstream_json("tooling-blobs.json"));

/// The two deliberate differences from pantheon-adr's files, both in .rumdl.toml: the scaffold's exclude entries and the MD041 table.
/// The pull request template starts with an HTML comment and a level 2 heading, so MD041 can never pass for it, and the rendered hook
/// would fail the first commit of every project. release-please writes the changelog, so it is not linted. The same text is in
/// pkl/Builtins/rumdl/Builtin.pkl; the test below reverses both to hash the upstream file.
const RUMDL_EXCLUDE: &str = "exclude = [\n  # The Rust build folder is generated.\n  \"target/**\",\n  # release-please writes the changelog, so its formatting is not the repository's to change.\n  \"CHANGELOG.md\",\n]";
const RUMDL_IGNORES: &str = "\n# The pull request template starts with an HTML comment and a level 2 heading, so MD041 can never pass for it.\n# The glob covers the two assets the pull-request-template builtin renders, and starts with **/ because a literal\n# path inside a dot-directory does not match in rumdl 0.3.x. Every other file is still checked by MD041.\n[per-file-ignores]\n\"**/pull_request_template*.md\" = [\"MD041\"]\n";
const RUMDL_UPSTREAM_EXCLUDE: &str = "exclude = [\"target/**\"]";

/// The rendered .rumdl.toml with the scaffold's two changes reversed, so it can be hashed against pantheon-adr's blob.
fn as_pantheon_adr_rumdl(text: &str) -> String {
    let text = text
        .strip_suffix(RUMDL_IGNORES)
        .expect("the scaffold's per-file-ignores table at the end of .rumdl.toml");
    text.replacen(RUMDL_EXCLUDE, RUMDL_UPSTREAM_EXCLUDE, 1)
}

/// The rendered agnix-file-issues.sh with its labels written out again, as pantheon-adr's copy has them: the shared recipe of issue #530
/// passes them as variables whose defaults are those same labels.
fn as_pantheon_adr_agnix_issues(text: &str) -> String {
    text.replacen("\"${ISSUE_LABEL:-bug}\"", "bug", 1).replacen(
        "\"${WARNING_ISSUE_LABEL:-enhancement}\"",
        "enhancement",
        1,
    )
}

/// The nine scripts the four repos share (baseline SP-0.1): two come from baseFiles, seven from toolingFiles.
const NINE: [&str; 9] = [
    "agnix-assemble-comment",
    "agnix-file-issues",
    "agnix-introduced-errors",
    "auto-rebase",
    "cargo-deny",
    "check-commit-types",
    "check-inline-scripts",
    "release-automerge",
    "sync-labels",
];

fn nine() -> Vec<String> {
    NINE.iter()
        .map(|n| format!(".github/scripts/{n}.sh"))
        .collect()
}

#[test]
fn the_tooling_files_are_the_nine_shared_scripts_check_toolchain_version_sh_the_secret_scan_scripts_the_ctxharness_scripts_the_two_configs_and_the_base_files()
 {
    let mut got = paths(&CONTRACT);
    got.sort();
    assert_eq!(
        got,
        [
            ".claude/settings.json",
            ".github/aislop/.mise/locks/npm-aislop/0.25.1~47cfe087/aube-lock.yaml",
            ".github/aislop/.mise/locks/npm-aislop/0.25.1~47cfe087/package.json",
            ".github/aislop/mise.lock",
            ".github/aislop/mise.toml",
            ".github/ctxharness/.mise/locks/npm-ctxharness/0.6.0/aube-lock.yaml",
            ".github/ctxharness/.mise/locks/npm-ctxharness/0.6.0/package.json",
            ".github/ctxharness/mise.lock",
            ".github/ctxharness/mise.toml",
            ".github/deny.toml",
            ".github/scripts/agnix-assemble-comment.sh",
            ".github/scripts/agnix-file-issues.sh",
            ".github/scripts/agnix-introduced-errors.sh",
            ".github/scripts/auto-rebase.sh",
            ".github/scripts/betterleaks-assemble-comment.sh",
            ".github/scripts/betterleaks-scan.sh",
            ".github/scripts/cargo-deny-report.sh",
            ".github/scripts/cargo-deny.sh",
            ".github/scripts/changed-paths.sh",
            ".github/scripts/check-branch-skew.sh",
            ".github/scripts/check-commit-types.sh",
            ".github/scripts/check-inline-scripts.sh",
            // The no-cache-files Builtin's script (#209); no_cache_files.rs checks it.
            ".github/scripts/check-no-cache-files.sh",
            ".github/scripts/check-toolchain-version.sh",
            ".github/scripts/ctxharness-file-issues.sh",
            ".github/scripts/ctxharness-report.sh",
            ".github/scripts/label-conflicts.sh",
            ".github/scripts/pr-agent-served-by.sh",
            ".github/scripts/release-automerge.sh",
            ".github/scripts/release-command.sh",
            ".github/scripts/scaffold-check-comment.sh",
            ".github/scripts/set-issue-fields.sh",
            ".github/scripts/sync-labels.sh",
            ".rumdl.toml",
            "rust-toolchain.toml",
        ]
    );
}

#[test]
fn all_nine_shared_scripts_render_executable_and_every_config_renders_not_executable() {
    for path in nine() {
        assert_eq!(mode(&CONTRACT, &path), "0755", "{path}");
    }
    for path in [
        ".claude/settings.json",
        ".github/deny.toml",
        ".rumdl.toml",
        "rust-toolchain.toml",
    ] {
        assert_eq!(mode(&CONTRACT, path), "0644", "{path}");
    }
}

#[test]
fn every_file_is_an_owned_file_with_content_and_the_phase_3_files_use_no_escape_hatch() {
    for f in CONTRACT["files"].as_array().unwrap() {
        let path = f["path"].as_str().unwrap();
        assert_eq!(f["class"], "owned", "{path}");
        assert!(f.get("content").is_some(), "{path}");
    }
    assert_eq!(CONTRACT["escapeHatch"]["uses"], 0);
}

/// The nine TypeScript tests, one for each entry of `tooling-blobs.json`: every file is the blob pinned there, which is the
/// pantheon-adr file unless the entry's `note` says the package has moved on, and `.rumdl.toml` is that file with the scaffold's
/// exclude entries and per-file-ignores table.
#[test]
fn each_pinned_file_renders_byte_for_byte_as_the_pinned_pantheon_adr_file_and_rumdl_toml_with_its_two_changes()
 {
    let pinned = PINNED.as_object().unwrap();
    assert_eq!(pinned.len(), 9);
    for (path, entry) in pinned {
        let blob = entry["blob"].as_str().unwrap();
        let text = &ungrouped(content(&CONTRACT, path));
        if path == ".github/scripts/agnix-file-issues.sh" {
            assert_eq!(
                git_blob_sha(&as_pantheon_adr_agnix_issues(text)),
                blob,
                "{path}"
            );
            continue;
        }
        if path != ".rumdl.toml" {
            assert_eq!(git_blob_sha(text), blob, "{path}");
            continue;
        }
        assert!(text.contains(RUMDL_EXCLUDE));
        assert!(text.ends_with(RUMDL_IGNORES));
        assert_eq!(text.matches(RUMDL_IGNORES).count(), 1);
        assert_eq!(git_blob_sha(&as_pantheon_adr_rumdl(text)), blob);
    }
}

#[test]
fn the_rendered_rumdl_toml_ignores_md041_for_the_pull_request_templates_and_nowhere_else() {
    let toml = parse_toml(content(&CONTRACT, ".rumdl.toml"));
    let ignores = toml["per-file-ignores"]
        .as_table()
        .expect("per-file-ignores");
    assert_eq!(
        ignores.keys().collect::<Vec<_>>(),
        ["**/pull_request_template*.md"]
    );
    assert_eq!(
        ignores["**/pull_request_template*.md"].as_array().unwrap(),
        &vec![toml::Value::String("MD041".to_owned())]
    );
    let disabled = toml["global"]["disable"]
        .as_array()
        .expect("global.disable");
    assert!(!disabled.iter().any(|r| r.as_str() == Some("MD041")));
}

#[test]
fn the_rendered_rumdl_toml_excludes_the_build_folder_and_the_changelog_and_no_archive_folder() {
    let toml = parse_toml(content(&CONTRACT, ".rumdl.toml"));
    let exclude = toml["global"]["exclude"]
        .as_array()
        .expect("global.exclude");
    assert_eq!(
        exclude,
        &vec![
            toml::Value::String("target/**".to_owned()),
            toml::Value::String("CHANGELOG.md".to_owned()),
        ]
    );
}

#[test]
fn the_pinned_list_covers_the_seven_new_scripts_and_both_configs_and_the_nine_scripts_are_all_accounted_for()
 {
    let pinned = PINNED.as_object().unwrap();
    assert_eq!(pinned.len(), 9);
    let shared = nine()
        .into_iter()
        .filter(|p| {
            pinned.contains_key(p)
                || ["cargo-deny", "check-inline-scripts"]
                    .iter()
                    .any(|n| p.ends_with(&format!("{n}.sh")))
        })
        .count();
    assert_eq!(shared, 9);
}

#[test]
fn the_one_script_that_is_not_executable_upstream_is_rendered_executable_on_purpose_and_it_is_the_only_one()
 {
    let differs: Vec<&str> = PINNED
        .as_object()
        .unwrap()
        .iter()
        .filter(|(p, entry)| {
            p.ends_with(".sh")
                && entry["upstreamMode"] != "100755"
                && file(&CONTRACT, p)["mode"] == "0755"
        })
        .map(|(p, _)| p.as_str())
        .collect();
    assert_eq!(differs, [".github/scripts/sync-labels.sh"]);
}
