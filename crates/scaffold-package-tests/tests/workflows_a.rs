//! Ported from `runner/test/workflows-a.test.ts`: the first six workflows and the four config files they use, against the pinned
//! pantheon-adr copies.

use scaffold_core::paths::WORKFLOWS_PREFIX;
use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{
    actionlint, content, expect_pins, file, git_blob_sha, jobs, mode, paths, read, render,
    ungrouped, unpin, upstream_json, with_root_config_paths, without_path_policy,
    without_release_checks_gate, without_retired_labels_path, workflow_path,
};
use scaffold_package_tests::presence::{COMPOSITION, eval_config, render as render_composition};
use scaffold_package_tests::{compare_directives, compare_workflows, parse_toml, parse_yaml};
use serde_json::{Value, json};
use std::sync::LazyLock;

static CONTRACT: LazyLock<Value> = LazyLock::new(|| render("workflows-a"));

const WORKFLOWS: [(&str, &str); 6] = [
    ("plumber", "a3468d27b20b77bb39909a2dbf22b173bf059d13"),
    ("sync-labels", "b81cb37d260a91399939b25198803c339992418a"),
    ("pr-auto-rebase", "a9931a88d908eba56fe03f54d31a711f5c593e27"),
    (
        "release-automerge",
        "fd5d20a13f93b26d153222769188299204b93fc9",
    ),
    ("commit-types", "f507416d9636d72b9091220542d906188093c670"),
    (
        "conventional-commits",
        "e3e06519eaa74194c0052eeec358e6fcbf4d265c",
    ),
];

fn upstream(name: &str) -> String {
    read(&format!(
        "crates/scaffold-package-tests/upstream/workflows/{name}.yml"
    ))
}

fn rendered(name: &str) -> &'static str {
    content(&CONTRACT, &workflow_path(name))
}

/// `rendered` as the pinned copies name it.
fn as_pinned(name: &str) -> String {
    ungrouped(rendered(name))
}

#[test]
fn the_pinned_upstream_copies_are_the_pantheon_adr_workflows_at_1e2fd46_identical_in_all_four_repositories()
 {
    for (name, blob) in WORKFLOWS {
        assert_eq!(git_blob_sha(&upstream(name)), blob, "{name}");
    }
}

#[test]
fn wave_a_renders_the_six_workflows_the_config_files_they_use_the_seeds_and_the_issue_forms() {
    let mut got = paths(&CONTRACT);
    got.sort();
    assert_eq!(
        got,
        [
            ".github/ISSUE_TEMPLATE/bug_report.yml",
            ".github/ISSUE_TEMPLATE/config.yml",
            ".github/ISSUE_TEMPLATE/documentation.yml",
            ".github/ISSUE_TEMPLATE/enhancement.yml",
            ".github/ISSUE_TEMPLATE/question.yml",
            ".github/ISSUE_TEMPLATE/spike.yml",
            ".github/betterleaks.toml",
            ".github/commit-types.txt",
            ".github/ctxharness-ignore",
            ".github/ctxharness.yml",
            ".github/labels.retired.txt",
            ".github/labels.txt",
            ".github/plumber.yaml",
            ".github/pull_request_template.md",
            workflow_path!("ci-commit-types.yml"),
            workflow_path!("pr-auto-rebase.yml"),
            workflow_path!("pr-conventional-commits.yml"),
            workflow_path!("release-automerge.yml"),
            workflow_path!("repo-sync-labels.yml"),
            workflow_path!("scan-plumber.yml"),
        ]
    );
}

#[test]
fn the_one_per_file_ignore_in_the_rendered_rumdl_toml_is_for_the_pull_request_template_this_contract_renders()
 {
    let tooling = render("tooling");
    let toml = parse_toml(content(&tooling, ".rumdl.toml"));
    let ignored: Vec<&String> = toml["per-file-ignores"]
        .as_table()
        .expect("per-file-ignores")
        .keys()
        .collect();
    assert_eq!(ignored, ["**/pull_request_template*.md"]);
    assert!(file(&CONTRACT, ".github/pull_request_template.md").is_object());
}

/// The one line of `pr-conventional-commits.yml` that differs from the pinned pantheon-adr copy on purpose: the copy cancels
/// every older run, the package never cancels one on a bot's pull request (#1155).
const TITLE_CANCEL: &str =
    "  cancel-in-progress: ${{ github.event.pull_request.user.type != 'Bot' }}\n";
const UPSTREAM_TITLE_CANCEL: &str = "  cancel-in-progress: true\n";

/// The title workflow with that line as the pinned copy has it, so the rest of the file is still compared.
fn with_upstream_cancel(text: &str) -> String {
    assert_eq!(text.matches(TITLE_CANCEL).count(), 1, "{text}");
    text.replace(TITLE_CANCEL, UPSTREAM_TITLE_CANCEL)
}

/// The three tests the TypeScript generated for each of the six workflows.
macro_rules! workflow {
    ($module:ident, $name:expr) => {
        mod $module {
            use super::*;

            #[test]
            fn yml_equals_the_pinned_pantheon_adr_copy_under_the_p1_rule() {
                let candidate = match $name {
                    "sync-labels" => without_retired_labels_path(&as_pinned($name)),
                    "conventional-commits" => with_upstream_cancel(&as_pinned($name)),
                    _ => as_pinned($name),
                };
                let candidate = with_root_config_paths(&without_path_policy(
                    &without_release_checks_gate(&candidate),
                ));
                // The copies pass no `config-file`: plumber then reads `.plumber.yaml` itself (#389).
                let (candidate, _) =
                    without_lines_containing(&candidate, &["config-file: .plumber.yaml"]);
                let result =
                    compare_workflows(&unpin(&upstream($name)), &unpin(&candidate)).unwrap();
                assert!(result.equal, "{:?}", result.differences);
                assert!(result.duplicate_keys.is_empty());
            }

            #[test]
            fn yml_keeps_every_comment_a_tool_acts_on() {
                assert_eq!(
                    compare_directives(&upstream($name), &as_pinned($name)),
                    Vec::<String>::new()
                );
            }

            #[test]
            fn yml_keeps_its_job_ids_and_job_names_which_the_required_status_checks_depend_on() {
                assert_eq!(
                    jobs(&without_path_policy(&as_pinned($name))),
                    jobs(&upstream($name))
                );
            }
        }
    };
}

workflow!(plumber, "plumber");
workflow!(sync_labels, "sync-labels");
workflow!(release_automerge, "release-automerge");
workflow!(commit_types, "commit-types");
workflow!(conventional_commits, "conventional-commits");

/// The one line the package adds to `pr-auto-rebase.yml` on top of the pinned pantheon-adr copy: the mint step asks for the `workflows` permission,
/// because GitHub refuses to update a pull request branch that changes a workflow file without it (issue #183). It is removed by content, so the rest
/// of the file is still compared with the pinned copy.
const AUTO_REBASE_ADDED: &str = "permission-workflows: write";

fn without_line(text: &str, needle: &str) -> String {
    text.lines()
        .filter(|line| line.trim() != needle)
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

#[test]
fn pr_auto_rebase_equals_the_pinned_pantheon_adr_copy_except_for_the_workflows_permission() {
    let text = &as_pinned("pr-auto-rebase");
    assert!(
        text.contains(AUTO_REBASE_ADDED),
        "the App token asks for workflows write: {text}"
    );
    let result = compare_workflows(
        &unpin(&upstream("pr-auto-rebase")),
        &unpin(&without_line(text, AUTO_REBASE_ADDED)),
    )
    .unwrap();
    assert!(result.equal, "{:?}", result.differences);
    assert!(result.duplicate_keys.is_empty());
}

#[test]
fn pr_auto_rebase_keeps_every_comment_a_tool_acts_on_and_its_job_ids() {
    assert_eq!(
        compare_directives(&upstream("pr-auto-rebase"), &as_pinned("pr-auto-rebase")),
        Vec::<String>::new()
    );
    assert_eq!(
        jobs(&as_pinned("pr-auto-rebase")),
        jobs(&upstream("pr-auto-rebase"))
    );
}

#[test]
fn the_zizmor_ignore_comment_on_the_pull_request_target_trigger_is_rendered_on_the_on_line() {
    let text = &as_pinned("conventional-commits");
    assert!(
        text.contains("\n'on': # zizmor: ignore[dangerous-triggers] reads only the PR title; checks out and runs no PR code\n"),
        "{text}"
    );
}

/// The lines the package adds to `.plumber.yaml` on top of the pantheon-adr copy: the trusted `jdx/mise-action` entry (0.4.2) and the trusted
/// `Swatinem/rust-cache` entry of a Rust repository (#234), and the trusted `ossf/scorecard-action` entry of the scorecard workflow (#229). They are removed by content, not by position, so that the rest of the file is still
/// compared with the pinned copy.
const PLUMBER_ADDED: [&str; 3] = [
    "- jdx/mise-action",
    "- Swatinem/rust-cache",
    "- ossf/scorecard-action",
];

/// The labels this package removes from the pantheon-adr `labels.txt`: `bug` and `enhancement`, because the issue type
/// carries the kind and `.github/labels.retired.txt` has `sync-labels` delete them (ADR-0027). They sat last in the pinned
/// copy, so the file is compared by appending them back: the rest is still the pinned copy.
const LABELS_REMOVED: [&str; 2] = [
    "bug|d73a4a|Something is not working\n",
    "enhancement|a2eeef|New feature or request\n",
];

/// The issue line that ends the package's `pull_request_template.md`, in place of the pantheon-adr copy's `Refs #`: the starter is
/// `Closes #`, with a comment naming the `Refs` rule (ADR-0058). The file is compared by putting the pinned ending back.
const TEMPLATE_ENDING: &str = "<!-- Closes #N when this pull request finishes the issue. Refs #N only for a Feature, or with a Remaining: line naming the criteria left. -->\nCloses #\n";
const TEMPLATE_PINNED_ENDING: &str = "Refs #\n";
/// The controls the package adds to `.plumber.yaml` on top of the pantheon-adr copy, each a whole block under `github.controls` with a
/// `# ISSUE-...` comment line above it (#704). They are made of lines such as `enabled: true` that the pinned copy also has, so they are
/// removed as named blocks, not line by line.
const PLUMBER_ADDED_CONTROLS: [&str; 2] = [
    "containerImageMustNotUseForbiddenTags",
    "pipelineMustNotUseDockerInDocker",
];

/// `text` without each named control block: its `    <name>:` line, every line indented deeper below it, and the `    # ISSUE-` comment
/// line directly above it. Returns how many blocks were removed.
fn without_control_blocks(text: &str, names: &[&str]) -> (String, usize) {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut kept: Vec<&str> = Vec::new();
    let mut removed = 0;
    let mut skipping = false;
    for line in lines {
        if skipping && line.starts_with("      ") {
            continue;
        }
        skipping = false;
        if names.iter().any(|name| line == format!("    {name}:\n")) {
            if kept
                .last()
                .is_some_and(|prev| prev.starts_with("    # ISSUE-"))
            {
                kept.pop();
            }
            removed += 1;
            skipping = true;
            continue;
        }
        kept.push(line);
    }
    (kept.concat(), removed)
}

fn without_lines_containing(text: &str, needles: &[&str]) -> (String, usize) {
    let mut kept = String::new();
    let mut removed = 0;
    for line in text.split_inclusive('\n') {
        if needles.iter().any(|needle| line.contains(needle)) {
            removed += 1;
        } else {
            kept.push_str(line);
        }
    }
    (kept, removed)
}

#[test]
fn the_four_config_files_are_the_pinned_pantheon_adr_files_apart_from_the_labels_and_plumber_lines_they_change()
 {
    let blobs = upstream_json("workflow-files-blobs.json");
    let blobs = blobs.as_object().unwrap();
    assert_eq!(blobs.len(), 4);
    for (path, blob) in blobs {
        let at = if path == ".plumber.yaml" {
            ".github/plumber.yaml"
        } else {
            path
        };
        let text = &with_root_config_paths(&ungrouped(content(&CONTRACT, at)));
        // .plumber.yaml has three trusted actions and two control blocks more than the pantheon-adr copy, labels.txt two lines fewer and
        // the pull request template another ending; every other file has none of these.
        let (text, changed, wanted) = if path == ".plumber.yaml" {
            let (text, blocks) = without_control_blocks(text, &PLUMBER_ADDED_CONTROLS);
            let (text, removed) = without_lines_containing(&text, &PLUMBER_ADDED);
            (
                text,
                removed + blocks,
                PLUMBER_ADDED.len() + PLUMBER_ADDED_CONTROLS.len(),
            )
        } else if path == ".github/labels.txt" {
            // The `conflict` line is the pr-conflict-label Builtin's, which pantheon-adr's copy does not have.
            // The `release-paused` line is release-automerge's, which pantheon-adr's copy does not have either.
            let (text, _) =
                without_lines_containing(text, &["conflict|b60205|", "release-paused|fbca04|"]);
            (
                format!("{text}{}", LABELS_REMOVED.concat()),
                LABELS_REMOVED.len(),
                2,
            )
        } else if path == ".github/pull_request_template.md" {
            match text.strip_suffix(TEMPLATE_ENDING) {
                Some(head) => (format!("{head}{TEMPLATE_PINNED_ENDING}"), 1, 1),
                None => (text.to_string(), 0, 1),
            }
        } else {
            (text.to_string(), 0, 0)
        };
        assert_eq!(changed, wanted, "{path}");
        assert_eq!(git_blob_sha(&text), blob.as_str().unwrap(), "{path}");
        assert_eq!(mode(&CONTRACT, at), "0644", "{path}");
    }
}

#[test]
fn the_plumber_configuration_trusts_the_mise_rust_cache_and_scorecard_actions_by_name_and_keeps_the_five_other_trusted_actions()
 {
    let doc =
        scaffold_package_tests::parse_yaml(content(&CONTRACT, ".github/plumber.yaml")).unwrap();
    let trusted: Vec<&str> = doc["github"]["controls"]["githubActionMustComeFromAuthorizedSources"]
        ["trustedGithubActions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(
        trusted,
        [
            "getplumber/plumber",
            "googleapis/release-please-action",
            "peter-evans/find-comment",
            "peter-evans/create-or-update-comment",
            "ossf/scorecard-action",
            "zizmorcore/zizmor-action",
            "jdx/mise-action",
            "Swatinem/rust-cache",
        ]
    );
    // The pin check is a separate control and stays on: trusting a name does not trust an unpinned ref.
    assert_eq!(
        doc["github"]["controls"]["actionsMustBePinnedByCommitSha"]["enabled"],
        true
    );
}

#[test]
fn the_pins_are_the_three_actions_the_workflows_use_each_a_commit_with_a_version_tag() {
    expect_pins(
        &CONTRACT["pins"],
        &[
            "actions/checkout",
            "actions/create-github-app-token",
            "getplumber/plumber",
        ],
    );
}

#[test]
fn wave_a_uses_no_escape_hatch() {
    assert_eq!(CONTRACT["escapeHatch"]["uses"], 0);
}

#[test]
fn the_app_client_id_is_an_option_with_the_pantheon_ai_bot_id_as_the_default() {
    for name in ["pr-auto-rebase", "release-automerge"] {
        assert!(
            rendered(name).contains("client-id: Iv23ligzn16vkDCWfHgc"),
            "{name}"
        );
    }
    let custom = render("workflows-a-client-id");
    for name in ["pr-auto-rebase", "release-automerge"] {
        let text = content(&custom, &workflow_path(name));
        assert!(text.contains("client-id: Iv-test-client-id"), "{name}");
        assert!(!text.contains("Iv23ligzn16vkDCWfHgc"), "{name}");
    }
}

/// actionlint over the render (plan task 4.4). It reads the workflow files and, when shellcheck is on the PATH, also checks the run scripts.
#[test]
fn actionlint_is_clean_on_the_six_rendered_workflows() {
    let workflows: Vec<(&str, &str)> = CONTRACT["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["path"].as_str().unwrap().starts_with(WORKFLOWS_PREFIX))
        .map(|f| (f["path"].as_str().unwrap(), f["content"].as_str().unwrap()))
        .collect();
    assert_eq!(workflows.len(), 6);
    assert_eq!(actionlint(&workflows), "");
}

/// Phase 7 benefit test (task 7.6): the one canonical change released as 0.1.4. plumber.yml says it is generated, in its header comment, so
/// the change reaches every repository as a comment-only difference, which the proof already accepts.
const NOTICE: &str = "# Generated by pantheon-scaffold from the scaffold config: change it there, not in this file.\n";

#[test]
fn plumber_yml_ends_its_header_with_the_notice_that_it_is_generated_and_no_other_workflow_carries_it()
 {
    let text = &as_pinned("plumber");
    assert!(text.starts_with("# CI/CD security scan"));
    assert!(text.contains(&format!("#\n{NOTICE}name: Plumber\n")));
    for (name, _) in WORKFLOWS.iter().filter(|(n, _)| *n != "plumber") {
        assert!(!rendered(name).contains(NOTICE), "{name}");
    }
}

// The title check starts on `options.conventionalCommitsEvent`. The fixture above sets `pull_request_target`, so that the render is compared with the
// pantheon-adr copy; these tests render the default and the other values.
const TARGET: &str = "conventionalCommitsEvent = \"pull_request_target\"";

fn title_workflow(extra: &str) -> String {
    render_composition(&[], extra)
        .remove(workflow_path!("pr-conventional-commits.yml"))
        .expect("the title workflow is rendered")
}

/// The job and its steps, which do not depend on the event.
fn jobs_of(text: &str) -> &str {
    &text[text.find("\njobs:").expect("a jobs section")..]
}

#[test]
fn the_title_check_starts_on_pull_request_by_default_with_no_zizmor_comment() {
    let text = title_workflow("");
    assert!(
        text.contains("\n'on':\n  pull_request:\n    types:\n"),
        "{text}"
    );
    assert!(
        !text.contains("zizmor"),
        "no ignore comment is needed: {text}"
    );
    assert!(
        text.contains("options.conventionalCommitsEvent"),
        "the header says how to change it: {text}"
    );
    let trigger = text.split("\njobs:").next().unwrap();
    let on_lines: Vec<&str> = trigger
        .lines()
        .filter(|l| !l.starts_with('#') && l.contains("pull_request_target"))
        .collect();
    assert_eq!(on_lines, Vec::<&str>::new(), "{text}");
}

#[test]
fn the_option_selects_pull_request_target_and_the_render_is_the_pantheon_adr_workflow_under_the_p1_rule()
 {
    let text = title_workflow(TARGET);
    assert_eq!(text, rendered("conventional-commits"));
    let text = with_upstream_cancel(&ungrouped(&text));
    let result = compare_workflows(&upstream("conventional-commits"), &text).unwrap();
    assert!(result.equal, "{:?}", result.differences);
    assert_eq!(
        compare_directives(&upstream("conventional-commits"), &text),
        Vec::<String>::new()
    );
}

#[test]
fn the_event_changes_the_trigger_and_the_header_and_nothing_in_the_job() {
    let default = title_workflow("");
    let target = title_workflow(TARGET);
    assert_ne!(default, target);
    assert_eq!(jobs_of(&default), jobs_of(&target));
}

/// release-please pushes its branch and edits the description at once, so `synchronize` and `edited` start two runs. A
/// cancelled run stays on the commit, and GitHub counts it for the required check when its check suite is the newer one
/// (#1155). A person's pull request still cancels the older run, whose title may be stale.
#[test]
fn runs_on_a_bot_pull_request_are_never_cancelled() {
    for event in ["pull_request", "pull_request_target"] {
        let text = title_workflow(&format!("conventionalCommitsEvent = \"{event}\""));
        let workflow = parse_yaml(&text).expect("the workflow parses");
        assert!(workflow["on"].get(event).is_some(), "{text}");
        assert_eq!(
            workflow["concurrency"],
            json!({
                "group": "${{ github.workflow }}-${{ github.event.pull_request.number }}",
                "cancel-in-progress": "${{ github.event.pull_request.user.type != 'Bot' }}"
            }),
            "{event}"
        );
    }
}

#[test]
fn an_event_that_is_not_one_of_the_two_is_an_error_that_names_the_option() {
    let err = eval_config(&[], "conventionalCommitsEvent = \"push\"", COMPOSITION, "").unwrap_err();
    assert!(err.contains("conventionalCommitsEvent"), "{err}");
}
