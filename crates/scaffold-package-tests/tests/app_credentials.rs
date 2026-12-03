//! The GitHub App options (issue #183): the App's name, the client id (literal or secret), the two secret names, and the "not configured" guard of
//! `options.appCredentials = "optional"`. The default render has to stay what the four pantheon repositories carry today.

use std::collections::BTreeMap;

use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::eval;
use scaffold_package_tests::presence::config;
use serde_json::Value;

/// The whole workflow layer, plus the consumer upgrade workflow, which `standardWorkflows` leaves to the repository.
const COMPOSITION: &str = "workflows {\n  ...Builtins.standardWorkflows(options)\n  [\"upgrade-scaffold\"] = Builtins.upgradeWorkflow(options)\n}\nfiles {\n  ...Builtins.standardFiles(options)\n  ...Builtins.baseFiles(options)\n  ...Builtins.toolingFiles(options)\n}";

/// The release shape that renders release-bump too, so every workflow that mints a token is present.
const DRAFT: &str = "binary = false; releaseShape = \"draft\"; versionFile = \"pkl/PklProject\"";

/// The five workflows that mint a token: the four standard ones and the consumer upgrade workflow.
const MINTING: [&str; 5] = [
    ".github/workflows/pr-auto-rebase.yml",
    ".github/workflows/release-automerge.yml",
    ".github/workflows/release-please.yml",
    ".github/workflows/release-bump.yml",
    ".github/workflows/upgrade-scaffold.yml",
];

fn render(extra: &str) -> BTreeMap<String, String> {
    let (_keep, path) = config(&[], extra, COMPOSITION, "");
    let contract = eval(&path).unwrap_or_else(|e| panic!("{extra}: {e}"));
    contract["files"]
        .as_array()
        .expect("a contract has files")
        .iter()
        .map(|f| {
            (
                f["path"].as_str().expect("a file has a path").to_owned(),
                f["content"].as_str().unwrap_or("").to_owned(),
            )
        })
        .collect()
}

fn text<'a>(files: &'a BTreeMap<String, String>, path: &str) -> &'a str {
    files
        .get(path)
        .unwrap_or_else(|| panic!("no file {path}; files: {:?}", files.keys()))
}

fn workflow(files: &BTreeMap<String, String>, path: &str) -> Value {
    parse_yaml(text(files, path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn jobs(workflow: &Value) -> Vec<&Value> {
    workflow["jobs"]
        .as_object()
        .expect("a workflow has jobs")
        .values()
        .collect()
}

/// The steps of the one job of each of these workflows.
fn steps(workflow: &Value) -> Vec<&Value> {
    jobs(workflow)
        .into_iter()
        .flat_map(|job| job["steps"].as_array().expect("a job has steps"))
        .collect()
}

#[test]
fn the_default_render_still_mints_the_pantheon_ai_bot_token_from_the_org_secret() {
    let files = render(DRAFT);
    for path in MINTING {
        let text = text(&files, path);
        assert!(
            text.contains("Mint pantheon-ai-bot token"),
            "{path}: the mint step name"
        );
        assert!(
            text.contains("client-id: Iv23ligzn16vkDCWfHgc"),
            "{path}: the org App's client id"
        );
        assert!(
            text.contains("private-key: ${{ secrets.GH_APP_PRIVATE_KEY }}"),
            "{path}: the org secret"
        );
        assert!(
            !text.contains("APP_CONFIGURED"),
            "{path}: no guard unless appCredentials is optional"
        );
    }
}

#[test]
fn the_app_name_and_both_secret_names_follow_the_options() {
    let extra = format!(
        "{DRAFT}; appName = \"all-lights-green\"; appClientIdSecret = \"RELEASE_APP_CLIENT_ID\"; appPrivateKeySecret = \"RELEASE_APP_PRIVATE_KEY\"; appCredentials = \"optional\""
    );
    let files = render(&extra);
    for path in MINTING {
        let text = text(&files, path);
        assert!(!text.contains("pantheon-ai-bot"), "{path}: the App name");
        assert!(
            !text.contains("GH_APP_PRIVATE_KEY"),
            "{path}: the private key secret"
        );
        assert!(
            !text.contains("Iv23ligzn16vkDCWfHgc"),
            "{path}: the client id is read from the secret"
        );
        assert!(
            text.contains("Mint all-lights-green token"),
            "{path}: the mint step names the App"
        );
        assert!(
            text.contains("client-id: ${{ secrets.RELEASE_APP_CLIENT_ID }}"),
            "{path}: the client id secret"
        );
        assert!(
            text.contains("private-key: ${{ secrets.RELEASE_APP_PRIVATE_KEY }}"),
            "{path}: the private key secret"
        );
        assert!(
            text.contains("all-lights-green app not configured"),
            "{path}: the notice names the App"
        );
    }
    assert!(
        text(&files, ".github/workflows/release-please.yml")
            .contains("Uses the all-lights-green App token"),
        "the release-please header names the App"
    );
    assert!(
        text(&files, ".github/workflows/upgrade-scaffold.yml")
            .contains("git -c user.name=\"all-lights-green[bot]\""),
        "the upgrade pull request commits as the App"
    );
}

#[test]
fn the_guard_tests_the_secrets_once_in_a_job_level_env_value() {
    let extra = format!(
        "{DRAFT}; appClientIdSecret = \"RELEASE_APP_CLIENT_ID\"; appPrivateKeySecret = \"RELEASE_APP_PRIVATE_KEY\"; appCredentials = \"optional\""
    );
    let files = render(&extra);
    for path in MINTING {
        for job in jobs(&workflow(&files, path)) {
            assert_eq!(
                job["env"]["APP_CONFIGURED"],
                "${{ secrets.RELEASE_APP_CLIENT_ID != '' && secrets.RELEASE_APP_PRIVATE_KEY != '' }}",
                "{path}: the secrets are tested at job level, because a step if: cannot read secrets"
            );
        }
    }
}

#[test]
fn the_first_step_says_nothing_is_configured_and_every_later_step_needs_the_app() {
    let extra = format!("{DRAFT}; appCredentials = \"optional\"");
    let files = render(&extra);
    for path in MINTING {
        for job in jobs(&workflow(&files, path)) {
            let steps = job["steps"].as_array().expect("a job has steps");
            let notice = &steps[0];
            assert_eq!(
                notice["if"], "env.APP_CONFIGURED != 'true'",
                "{path}: the notice runs when the App is not configured"
            );
            assert!(
                notice["run"]
                    .as_str()
                    .unwrap()
                    .starts_with("echo \"::notice::"),
                "{path}: the notice is visible in the run"
            );
            for step in &steps[1..] {
                let condition = step["if"]
                    .as_str()
                    .unwrap_or_else(|| panic!("{path}: a guarded step has no if: {step}"));
                assert!(
                    condition.contains("env.APP_CONFIGURED == 'true'"),
                    "{path}: {condition}"
                );
            }
        }
    }
}

#[test]
fn without_a_client_id_secret_the_guard_tests_the_private_key_only() {
    let extra = format!(
        "{DRAFT}; appPrivateKeySecret = \"RELEASE_APP_PRIVATE_KEY\"; appCredentials = \"optional\""
    );
    let files = render(&extra);
    for path in MINTING {
        for job in jobs(&workflow(&files, path)) {
            assert_eq!(
                job["env"]["APP_CONFIGURED"], "${{ secrets.RELEASE_APP_PRIVATE_KEY != '' }}",
                "{path}"
            );
        }
        assert!(
            text(&files, path).contains("client-id: Iv23ligzn16vkDCWfHgc"),
            "{path}: the literal client id stays"
        );
    }
}

#[test]
fn the_guarded_workflows_pass_actionlint() {
    let extra = format!(
        "{DRAFT}; appClientIdSecret = \"RELEASE_APP_CLIENT_ID\"; appPrivateKeySecret = \"RELEASE_APP_PRIVATE_KEY\"; appCredentials = \"optional\""
    );
    let files = render(&extra);
    let workflows: Vec<(&str, &str)> = MINTING
        .iter()
        .map(|path| (*path, text(&files, path)))
        .collect();
    assert_eq!(scaffold_package_tests::pkg::actionlint(&workflows), "");
}

#[test]
fn the_guard_keeps_a_condition_a_step_or_job_already_has() {
    let extra = format!("{DRAFT}; appCredentials = \"optional\"");
    let files = render(&extra);
    let upgrade = workflow(&files, ".github/workflows/upgrade-scaffold.yml");
    let bump = workflow(&files, ".github/workflows/release-bump.yml");
    let upgrade_step = steps(&upgrade)
        .into_iter()
        .find(|s| {
            s["run"]
                .as_str()
                .is_some_and(|r| r.contains("pantheon-scaffold upgrade"))
        })
        .expect("the upgrade step");
    assert_eq!(
        upgrade_step["if"],
        "env.APP_CONFIGURED == 'true' && steps.latest.outputs.needed == 'true'"
    );
    assert_eq!(
        jobs(&bump)[0]["if"],
        "github.event.workflow_run.conclusion == 'success' && github.event.workflow_run.event == 'push'",
        "the job's own if: is untouched"
    );
}
