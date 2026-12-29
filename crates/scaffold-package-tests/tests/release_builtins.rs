//! Ported from `runner/test/release-builtins.test.ts`: the release options (releaseShape, releaseAutomerge, versionFile, versionCommitScope and
//! seedReleaseConfig) and what the release-please, release-automerge and release-bump builtins render for them. Every error case is reached
//! through Presence.forOptions, which every aggregator reads.

use regex::Regex;
use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{eval, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const COMPOSITION: &str = "workflows { ...Builtins.standardWorkflows(options) }\nfiles {\n  ...Builtins.standardFiles(options)\n  ...Builtins.baseFiles(options)\n  ...Builtins.toolingFiles(options)\n}";

#[derive(Clone)]
struct Rendered {
    class: String,
    mode: String,
    content: String,
}

fn try_render(extra: &str, without: &[&str]) -> Result<BTreeMap<String, Rendered>, String> {
    let list = without
        .iter()
        .map(|w| format!("\"{w}\""))
        .collect::<Vec<_>>()
        .join("; ");
    let crate_name = if extra.contains("crateName") {
        ""
    } else {
        "crateName = \"demo\""
    };
    let dir = temp_dir();
    let config = dir.path().join("release.pkl");
    std::fs::write(
        &config,
        format!(
            "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\noptions {{\n  ecosystem = \"rust\"; toolchain = \"1.96.1\"\n  runnerVersion = \"0.1.9\"\n  skills = false\n  {crate_name}\n  {extra}\n  without {{ {list} }}\n}}\n{COMPOSITION}\n",
            root = root().display()
        ),
    )
    .unwrap();
    let contract = eval(&config)?;
    Ok(contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["path"].as_str().unwrap().to_owned(),
                Rendered {
                    class: f["class"].as_str().unwrap().to_owned(),
                    mode: f["mode"].as_str().unwrap().to_owned(),
                    content: f["content"].as_str().unwrap_or("").to_owned(),
                },
            )
        })
        .collect())
}

fn render(extra: &str) -> BTreeMap<String, Rendered> {
    try_render(extra, &[]).unwrap_or_else(|e| panic!("{extra}: {e}"))
}

fn text<'a>(files: &'a BTreeMap<String, Rendered>, path: &str) -> &'a str {
    &files
        .get(path)
        .unwrap_or_else(|| {
            panic!(
                "no file {path}; files: {}",
                files.keys().cloned().collect::<Vec<_>>().join(", ")
            )
        })
        .content
}

const DRAFT: &str = "binary = false; releaseShape = \"draft\"; versionFile = \"pkl/PklProject\"; versionCommitScope = \"pkl\"";
const RELEASE_PLEASE: &str = workflow_path!("release-please.yml");

#[test]
fn the_shape_follows_binary_unless_it_is_set_and_each_shape_has_its_own_header() {
    let dist = render("binary = true");
    assert!(text(&dist, RELEASE_PLEASE).contains("starts release.yml (cargo-dist)"));
    let published = render("binary = false");
    assert!(
        text(&published, RELEASE_PLEASE).contains("creates the vX.Y.Z tag and the GitHub Release")
    );
    let draft = render(DRAFT);
    let header = text(&draft, RELEASE_PLEASE);
    assert!(header.contains("a DRAFT release"));
    assert!(header.contains(
        "The version line of pkl/PklProject is updated through the x-release-please-version"
    ));
    assert!(!header.contains("tekhne"));
    let no_file = render("binary = false; releaseShape = \"draft\"");
    assert!(!text(&no_file, RELEASE_PLEASE).contains("version line of"));
}

#[test]
fn the_draft_shape_renders_the_publishing_script_the_others_do_not() {
    let draft = render(DRAFT);
    let script = draft
        .get(".github/scripts/publish-release.sh")
        .expect("the publishing script");
    assert_eq!(
        (script.class.as_str(), script.mode.as_str()),
        ("owned", "0755")
    );
    assert!(script.content.contains("DIST_DIR:-dist"));
    assert!(!render("binary = false").contains_key(".github/scripts/publish-release.sh"));
    assert!(!render("binary = true").contains_key(".github/scripts/publish-release.sh"));
}

#[test]
fn the_seeded_release_please_files_are_seeds_differ_by_shape_and_are_skipped_by_seed_release_config_false()
 {
    for (extra, release_type, path) in [
        ("binary = true", "rust", "crates/demo"),
        ("binary = false", "simple", "."),
        (DRAFT, "simple", "."),
    ] {
        let m = render(extra);
        assert_eq!(
            m[".github/release-please-config.json"].class, "seed",
            "{extra}"
        );
        assert_eq!(
            m[".github/release-please-manifest.json"].class, "seed",
            "{extra}"
        );
        let cfg: Value =
            serde_json::from_str(text(&m, ".github/release-please-config.json")).unwrap();
        let package = &cfg["packages"][path];
        assert!(!package.is_null(), "{extra}");
        let kind = if package["release-type"].is_null() {
            &cfg["release-type"]
        } else {
            &package["release-type"]
        };
        assert_eq!(kind, release_type, "{extra}");
        let manifest: Value =
            serde_json::from_str(text(&m, ".github/release-please-manifest.json")).unwrap();
        assert_eq!(manifest, json!({ ".": "0.0.0" }));
        let off = render(&format!("{extra}; seedReleaseConfig = false"));
        assert!(
            !(off.contains_key(".github/release-please-config.json")
                || off.contains_key(".github/release-please-manifest.json")),
            "{extra}"
        );
    }
    let dist: Value = serde_json::from_str(text(
        &render("binary = true"),
        ".github/release-please-config.json",
    ))
    .unwrap();
    assert_eq!(dist["skip-github-release"], true);
    assert!(dist["draft"].is_null());
    let draft: Value =
        serde_json::from_str(text(&render(DRAFT), ".github/release-please-config.json")).unwrap();
    assert_eq!(draft["draft"], true);
    assert_eq!(draft["force-tag-creation"], true);
    assert_eq!(draft["include-component-in-tag"], false);
    assert_eq!(
        draft["packages"]["."]["extra-files"],
        json!([{ "type": "generic", "path": "pkl/PklProject" }])
    );
}

#[test]
fn the_seeded_version_and_release_type_come_from_the_seed_options_in_every_shape() {
    for (extra, path) in [
        ("binary = true", "crates/demo"),
        ("binary = false", "."),
        (DRAFT, "."),
    ] {
        let seeded = format!("{extra}; seedReleaseVersion = \"1.2.2\"; seedReleaseType = \"node\"");
        let m = render(&seeded);
        let cfg: Value =
            serde_json::from_str(text(&m, ".github/release-please-config.json")).unwrap();
        let package = &cfg["packages"][path];
        let kind = if package["release-type"].is_null() {
            &cfg["release-type"]
        } else {
            &package["release-type"]
        };
        assert_eq!(kind, "node", "{seeded}");
        let manifest: Value =
            serde_json::from_str(text(&m, ".github/release-please-manifest.json")).unwrap();
        assert_eq!(manifest, json!({ ".": "1.2.2" }), "{seeded}");
    }
}

#[test]
fn a_seed_version_that_is_not_semver_or_a_release_type_that_is_not_a_name_is_an_error() {
    for bad in [
        "seedReleaseVersion = \"v1.2.2\"",
        "seedReleaseVersion = \"1.2\"",
        "seedReleaseType = \"Node JS\"",
        "seedReleaseType = \"\"",
    ] {
        let err = try_render(&format!("binary = false; {bad}"), &[])
            .err()
            .unwrap_or_else(|| panic!("{bad} rendered"));
        assert!(err.contains("Type constraint"), "{bad}: {err}");
    }
}

#[test]
fn the_seed_for_this_repositorys_options_is_the_committed_release_please_config_json() {
    let m = render(
        "binary = false; crateName = \"pantheon-scaffold\"; releaseShape = \"draft\"; versionFile = \"pkl/PklProject\"",
    );
    assert_eq!(
        text(&m, ".github/release-please-config.json"),
        read("release-please-config.json")
    );
}

#[test]
fn release_automerge_runs_on_the_monday_schedule_by_default_and_variable_keeps_the_notice() {
    let path = workflow_path!("release-automerge.yml");
    let default_files = render("binary = false");
    let always = text(&default_files, path);
    assert!(!always.contains("RELEASE_AUTOMERGE_SCHEDULE"));
    assert!(!always.contains("gate"));
    assert!(always.contains("cron: 37 8 * * 1"));
    let gated_files = render("binary = false; releaseAutomerge = \"variable\"");
    let gated = text(&gated_files, path);
    assert!(gated.contains("RELEASE_AUTOMERGE_SCHEDULE"));
    assert!(gated.contains("steps.gate.outputs.run == 'true'"));
    assert!(gated.contains("Scheduled run skipped"));
    assert!(gated.contains("workflow_dispatch"));
    let explicit_always = render("binary = false; releaseAutomerge = \"always\"");
    assert_eq!(text(&explicit_always, path), always);
}

/// #341: the hour a repository merges its release in is the repository's, not the package's, so the schedule is an option whose default
/// is the Monday cron this package has always rendered. A value that is not a five-field cron fails the render instead of reaching a
/// workflow that GitHub cannot read.
#[test]
fn release_automerge_cron_is_an_option_with_the_previous_monday_default() {
    let path = workflow_path!("release-automerge.yml");
    let default = render("binary = false");
    let wf = text(&default, path);
    assert!(wf.contains("cron: 37 8 * * 1"), "{wf}");

    let custom = render(
        "binary = false; releaseAutomerge = \"always\"; releaseAutomergeCron = \"17 2 * * 1\"",
    );
    let wf = text(&custom, path);
    assert!(wf.contains("cron: 17 2 * * 1"), "{wf}");
    assert!(!wf.contains("37 8 * * 1"), "{wf}");
}

#[test]
fn release_automerge_rejects_a_cron_that_is_not_five_fields() {
    let Err(err) = try_render("binary = false; releaseAutomergeCron = \"17 2 * *\"", &[]) else {
        panic!("a four-field cron must fail the render")
    };
    assert!(err.contains("releaseAutomergeCron"), "{err}");
}

/// #232, #523 and #1062: the script waits for the release PR's checks, has time for them, reads the main CI runs and the checks with the
/// workflow token, which the job lets read checks, statuses, pull requests, Actions runs and commits. The App token is not asked for a
/// permission the App may not have.
#[test]
fn release_automerge_reads_the_checks_with_the_workflow_token_and_has_time_to_wait_for_them() {
    for extra in [
        "binary = false",
        "binary = false; releaseAutomerge = \"variable\"",
    ] {
        let m = render(extra);
        let wf = text(&m, workflow_path!("release-automerge.yml"));
        assert!(wf.contains("timeout-minutes: 30"), "{extra}");
        assert!(wf.contains("CHECKS_TOKEN: ${{ github.token }}"), "{extra}");
        for permission in [
            "checks: read",
            "statuses: read",
            "pull-requests: read",
            "actions: read",
        ] {
            assert!(wf.contains(permission), "{extra}: {permission}");
        }
        assert!(!wf.contains("permission-checks"), "{extra}");
        let script = text(&m, ".github/scripts/release-automerge.sh");
        assert!(
            script.contains(
                "CI_WORKFLOWS=(ci.yml ci-testing.yml ci-inline-scripts.yml ci-mise.yml ci-bdd.yml)"
            ),
            "{extra}"
        );
    }
}

/// The script allows only the simple release type's files on its own; a Rust repository's workflow passes the files the rust type
/// writes (#348). A repository that is not Rust gets no such line: `ecosystem.rs` checks it has no Rust wording at all.
#[test]
fn release_automerge_passes_the_files_of_the_rust_release_type_to_the_file_guard() {
    let m = render("binary = false");
    let wf = text(&m, workflow_path!("release-automerge.yml"));
    assert!(
        wf.contains(r#"RELEASE_TYPE_FILES: '{"rust":["Cargo.toml","Cargo.lock"]}'"#),
        "{wf}"
    );
}

/// The rendered `release-automerge.yml` of a TypeScript repository with `extra` options.
fn typescript_automerge(extra: &str) -> String {
    let dir = temp_dir();
    let config = dir.path().join("node.pkl");
    std::fs::write(
        &config,
        format!(
            "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\noptions {{\n  ecosystem = \"typescript\"\n  runnerVersion = \"0.1.9\"\n  {extra}\n}}\n{COMPOSITION}\n",
            root = root().display()
        ),
    )
    .unwrap();
    let contract = eval(&config).unwrap_or_else(|e| panic!("{extra}: {e}"));
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == workflow_path!("release-automerge.yml"))
        .and_then(|f| f["content"].as_str())
        .expect("release-automerge.yml is rendered")
        .to_owned()
}

/// #657: a repository released with `release-type: node` gets the node files in the gate, beside the rust ones when it is Rust,
/// and a repository that does not set `seedReleaseType = "node"` renders exactly what it did.
#[test]
fn release_automerge_passes_the_files_of_the_node_release_type_when_the_seed_type_is_node() {
    let node = r#""node":["package.json","package-lock.json","npm-shrinkwrap.json","samples/package.json","/changelog.json"]"#;
    let typescript = typescript_automerge("seedReleaseType = \"node\"");
    assert!(
        typescript.contains(&format!("RELEASE_TYPE_FILES: '{{{node}}}'")),
        "{typescript}"
    );
    assert!(
        !typescript.contains("Cargo"),
        "no Rust wording: {typescript}"
    );
    let plain = typescript_automerge("");
    assert!(!plain.contains("RELEASE_TYPE_FILES"), "{plain}");
    let rust = render("binary = false; seedReleaseType = \"node\"");
    let wf = text(&rust, workflow_path!("release-automerge.yml"));
    assert!(
        wf.contains(&format!(
            r#"RELEASE_TYPE_FILES: '{{"rust":["Cargo.toml","Cargo.lock"],{node}}}'"#
        )),
        "{wf}"
    );
    let other = typescript_automerge("seedReleaseType = \"python\"");
    assert!(!other.contains("RELEASE_TYPE_FILES"), "{other}");
}

#[test]
fn release_bump_renders_only_with_version_file_as_a_workflow_and_a_script_that_name_the_file_and_the_scope()
 {
    let none = render("binary = false");
    assert!(
        !(none.contains_key(workflow_path!("release-bump.yml"))
            || none.contains_key(".github/scripts/release-bump.sh"))
    );
    let m = render(DRAFT);
    let wf = text(&m, workflow_path!("release-bump.yml"));
    assert!(wf.contains("workflows:\n    - release"));
    assert!(wf.contains("zizmor: ignore[dangerous-triggers]"));
    assert!(wf.contains("timeout-minutes: 45"));
    let script = text(&m, ".github/scripts/release-bump.sh");
    assert!(script.contains("version_file='pkl/PklProject'"));
    assert!(script.contains("chore(pkl): start $next"));
    assert!(script.contains("max_polls=\"${MAX_POLLS:-60}\""));
    assert_eq!(m[".github/scripts/release-bump.sh"].mode, "0755");
    assert!(text(&m, ".github/dependabot.yml").contains(workflow_path!("release-bump.yml")));
    let unscoped =
        render("binary = false; releaseShape = \"draft\"; versionFile = \"version.toml\"");
    assert!(text(&unscoped, ".github/scripts/release-bump.sh").contains("\"chore: start $next\""));
}

fn refused(extra: &str, without: &[&str], pattern: &str) {
    let error = try_render(extra, without)
        .err()
        .unwrap_or_else(|| panic!("{extra} was not refused"));
    assert!(
        Regex::new(pattern).unwrap().is_match(&error),
        "{extra}: {error}"
    );
}

#[test]
fn the_release_options_are_refused_with_a_message_that_names_what_is_wrong_whatever_is_rendered() {
    refused(
        "binary = true; releaseShape = \"draft\"",
        &[],
        r#"releaseShape = "draft" cannot be used with options\.binary = true"#,
    );
    refused(
        "versionCommitScope = \"pkl\"",
        &[],
        r"versionCommitScope is set but options\.versionFile is not",
    );
    refused(
        "binary = false; versionFile = \"pkl/PklProject\"",
        &[],
        r#"(?s)versionFile needs options\.releaseShape = "draft".*"published""#,
    );
    refused(DRAFT, &["release-bump"], r#"leaves out "release-bump""#);
    for bad in ["/etc/passwd", "../up", "it's", "a/../b"] {
        refused(
            &format!("binary = false; releaseShape = \"draft\"; versionFile = \"{bad}\""),
            &[],
            r"versionFile must be a plain path",
        );
    }
}

#[test]
fn release_bump_waits_for_the_workflow_that_the_release_shape_names() {
    let release = read(workflow_path!("release.yml"));
    assert!(
        Regex::new(r#"(?m)^name: "Release: Publish"$"#)
            .unwrap()
            .is_match(&release)
    );
}

#[test]
fn release_workflow_name_moves_the_workflow_and_dependabot_follows_it() {
    let files = render(
        "binary = false; dependabotGithubActions = \"on\"; releaseWorkflowName = \"release\"",
    );
    assert!(!files.contains_key(RELEASE_PLEASE));
    assert!(text(&files, workflow_path!("release.yml")).contains("name: 'Release: Pull request'"));
    let dependabot = text(&files, ".github/dependabot.yml");
    assert!(
        dependabot.contains(workflow_path!("release.yml")),
        "{dependabot}"
    );
    assert!(!dependabot.contains("release-please.yml"), "{dependabot}");
    assert!(
        text(&files, workflow_path!("release-automerge.yml"))
            .contains("push to main fires release.yml")
    );
}

#[test]
fn release_workflow_name_is_named_by_the_tagging_script_of_a_binary() {
    let files = render("binary = true; releaseWorkflowName = \"tagging\"");
    assert!(files.contains_key(workflow_path!("tagging.yml")));
    assert!(
        text(&files, ".github/scripts/tag-release.sh")
            .contains("Run by .github/workflows/tagging.yml.")
    );
}

#[test]
fn a_binary_gets_the_same_tagging_script_with_the_published_shape() {
    let path = ".github/scripts/tag-release.sh";
    let published = render("binary = true; releaseShape = \"published\"");
    let dist = render("binary = true");
    assert_eq!(text(&published, path), text(&dist, path));
    assert!(text(&dist, path).contains("labels[]=autorelease: tagged"));
    for without_binary in ["binary = false", DRAFT] {
        assert!(!render(without_binary).contains_key(path));
    }
}

#[test]
fn release_workflow_name_is_refused_where_it_cannot_be_used() {
    let taken = "options\\.releaseWorkflowName = \"release\" is taken";
    refused(
        "binary = true; releaseWorkflowName = \"release\"",
        &[],
        taken,
    );
    refused(
        &format!("{DRAFT}; releaseWorkflowName = \"release\""),
        &[],
        taken,
    );
    refused(
        "binary = false; releaseWorkflowName = \"release\"",
        &["release-please"],
        "options\\.releaseWorkflowName is set but options\\.without leaves out \"release-please\"",
    );
    refused(
        "binary = false; releaseWorkflowName = \"release.yml\"",
        &[],
        "releaseWorkflowName",
    );
}

/// #986: the release commands and the hold check come with release-automerge. A comment never cancels a running release, and the
/// script gets the same release type files as the Monday merge.
#[test]
fn release_automerge_brings_the_release_commands_and_the_hold_check() {
    let files = render("binary = false");
    let commands = text(&files, workflow_path!("release-command.yml"));
    assert!(commands.contains("types:\n    - created"), "{commands}");
    assert!(commands.contains("group: release-automerge"), "{commands}");
    assert!(!commands.contains("cancel-run"), "{commands}");
    assert!(
        commands.contains("run: bash .github/scripts/release-command.sh"),
        "{commands}"
    );
    let hold = text(&files, workflow_path!("release-hold.yml"));
    assert!(hold.contains("name: Release hold"), "{hold}");
    assert!(hold.contains("- unlabeled"), "{hold}");
}

/// #1062: the split layout's `ci-rust.yml` reaches the main CI gate through both workflows that run the script.
#[test]
fn a_rust_repository_passes_its_split_layout_ci_workflow_to_the_release_scripts() {
    let m = render("binary = false");
    for path in [
        workflow_path!("release-automerge.yml"),
        workflow_path!("release-command.yml"),
    ] {
        assert!(
            text(&m, path).contains("EXTRA_CI_WORKFLOWS: ci-rust.yml"),
            "{path}"
        );
    }
}
