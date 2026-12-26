//! The secrets builtin (issue #240): betterleaks gates pull requests and pushes to main on the commits they add and comments on the pull
//! request; kingfisher scans the whole history on a push to main, weekly and by hand. These tests fix the shape of the workflow, so a trigger,
//! permission, pin or guard cannot move without a test failing. pkl/Builtins/secrets/tests/betterleaks-*.bats cover the two scripts.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, file, mode, paths, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const WORKFLOW: &str = workflow_path!("scan-secrets.yml");

fn render(options: &str) -> Value {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; checksSummary = false; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options); ...Builtins.hkFiles(options); ...Builtins.miseFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("secrets.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn workflow(contract: &Value) -> Value {
    parse_yaml(content(contract, WORKFLOW)).expect("the workflow parses")
}

fn steps(job: &Value) -> &Vec<Value> {
    job["steps"].as_array().expect("a job has steps")
}

fn step<'a>(job: &'a Value, name: &str) -> &'a Value {
    steps(job)
        .iter()
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("a step named {name}"))
}

/// A constant of Tools.pkl, so a test does not repeat a pin.
fn tool(name: &str) -> String {
    let text = read("pkl/Tools.pkl");
    let prefix = format!("const {name}: String =");
    let line = text
        .lines()
        .find(|l| l.trim_start().starts_with(&prefix))
        .unwrap_or_else(|| panic!("Tools.pkl has {name}"));
    line.split('"').nth(1).expect("a quoted value").to_owned()
}

#[test]
fn every_repository_gets_the_workflow_the_two_scripts_and_the_seeded_config() {
    let contract = render("");
    let got = paths(&contract);
    for path in [
        WORKFLOW,
        ".github/scripts/betterleaks-scan.sh",
        ".github/scripts/betterleaks-assemble-comment.sh",
        ".github/betterleaks.toml",
    ] {
        assert!(got.iter().any(|p| p == path), "{path}");
    }
    assert_eq!(
        mode(&contract, ".github/scripts/betterleaks-scan.sh"),
        "0755"
    );
    assert_eq!(
        mode(&contract, ".github/scripts/betterleaks-assemble-comment.sh"),
        "0755"
    );
    assert_eq!(file(&contract, ".github/betterleaks.toml")["class"], "seed");
}

#[test]
fn leaving_secrets_out_renders_none_of_it() {
    let got = paths(&render(r#"without { "secrets" }"#));
    assert!(
        !got.iter()
            .any(|p| p == WORKFLOW || p.contains("betterleaks")),
        "{got:?}"
    );
}

#[test]
fn it_runs_on_pull_requests_pushes_to_main_weekly_and_by_hand_reading_contents_only() {
    let workflow = workflow(&render(""));
    let mut keys: Vec<&str> = workflow["on"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["pull_request", "push", "schedule", "workflow_dispatch"]
    );
    assert_eq!(workflow["on"]["push"]["branches"], json!(["main"]));
    assert_eq!(workflow["permissions"], json!({ "contents": "read" }));
}

#[test]
fn betterleaks_runs_on_every_event_with_the_whole_history_and_may_write_only_pull_request_comments()
{
    let workflow = workflow(&render(""));
    let job = &workflow["jobs"]["betterleaks"];
    assert!(job["if"].is_null(), "betterleaks runs on every event");
    assert_eq!(
        job["permissions"],
        json!({ "contents": "read", "pull-requests": "write" })
    );
    assert_eq!(steps(job)[0]["with"]["fetch-depth"], 0);
    assert_eq!(steps(job)[0]["with"]["persist-credentials"], false);
    let scan = step(job, "Scan");
    assert_eq!(scan["run"], "bash .github/scripts/betterleaks-scan.sh");
    assert!(scan["env"]["MODE"].as_str().unwrap().contains("'full'"));
}

#[test]
fn the_scanners_are_the_pinned_releases_checked_against_their_digests() {
    let workflow = workflow(&render(""));
    let betterleaks = step(
        &workflow["jobs"]["betterleaks"],
        "Install betterleaks (pinned digest)",
    );
    let version = tool("betterleaks");
    assert_eq!(
        betterleaks["env"]["URL"],
        format!(
            "https://github.com/betterleaks/betterleaks/releases/download/v{version}/betterleaks_{version}_linux_x64.tar.gz"
        )
    );
    assert_eq!(betterleaks["env"]["SHA256"], tool("betterleaksSha256"));
    assert!(
        betterleaks["run"]
            .as_str()
            .unwrap()
            .contains("sha256sum -c -")
    );
    let kingfisher = step(
        &workflow["jobs"]["kingfisher"],
        "Install kingfisher (pinned digest)",
    );
    assert_eq!(
        kingfisher["env"]["URL"],
        format!(
            "https://github.com/mongodb/kingfisher/releases/download/v{}/kingfisher-linux-x64.tgz",
            tool("kingfisher")
        )
    );
    assert_eq!(kingfisher["env"]["SHA256"], tool("kingfisherSha256"));
}

#[test]
fn the_comment_goes_only_to_a_pull_request_whose_token_can_write_it_and_is_updated_in_place() {
    let workflow = workflow(&render(""));
    let job = &workflow["jobs"]["betterleaks"];
    for name in [
        "Assemble the pull request comment",
        "Find the secret scan comment",
        "Post or update the secret scan comment",
    ] {
        let guard = step(job, name)["if"].as_str().unwrap();
        assert!(guard.starts_with("!cancelled() && "), "{name}");
        assert!(
            guard.contains("github.event.pull_request.head.repo.fork == false"),
            "{name}"
        );
        assert!(
            guard.contains("github.actor != 'dependabot[bot]'"),
            "{name}"
        );
    }
    assert_eq!(
        step(job, "Find the secret scan comment")["with"]["body-includes"],
        "## Secret scan"
    );
    assert_eq!(
        step(job, "Post or update the secret scan comment")["with"]["edit-mode"],
        "replace"
    );
    // The pull request's author, not `github.actor`: zizmor 1.32.0's bot-conditions audit crashes on `github.actor == 'dependabot[bot]'` here.
    assert!(
        step(job, "Say why there is no comment")["if"]
            .as_str()
            .unwrap()
            .contains("github.event.pull_request.user.login == 'dependabot[bot]'")
    );
    let gate = step(job, "Fail on findings");
    assert_eq!(
        gate["if"],
        "!cancelled() && steps.scan.outputs.outcome != 'clean'"
    );
    let last = steps(job).last().unwrap();
    assert_eq!(
        last["name"], "Fail on findings",
        "the gate runs after the comment"
    );
}

#[test]
fn kingfisher_never_runs_on_a_pull_request_and_fails_only_on_a_live_secret() {
    let workflow = workflow(&render(""));
    let job = &workflow["jobs"]["kingfisher"];
    assert_eq!(job["if"], "github.event_name != 'pull_request'");
    assert!(
        job["permissions"].is_null(),
        "kingfisher reads contents only"
    );
    assert_eq!(steps(job)[0]["with"]["fetch-depth"], 0);
    let run = step(job, "Scan the whole history")["run"].as_str().unwrap();
    assert!(run.contains("kingfisher scan . --git-history full --redact --no-update-check"));
    assert!(run.contains("205) echo \"::error::"));
    assert!(run.contains("200) echo \"::warning::"));
}

#[test]
fn the_rendered_workflow_passes_actionlint() {
    let contract = render("");
    assert_eq!(actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]), "");
}

fn shared_hooks(contract: &Value) -> &str {
    content(contract, ".github/hk.shared.pkl")
}

#[test]
fn the_betterleaks_hook_step_scans_the_staged_diff_and_says_so_when_the_tool_is_missing() {
    let contract = render("");
    let hooks = shared_hooks(&contract);
    assert!(hooks.contains(r#"["betterleaks"] {"#), "{hooks}");
    assert!(hooks.contains("betterleaks git --pre-commit --staged --redact --no-banner"));
    assert!(
        hooks.contains(
            "config=.github/betterleaks.toml; [ -f $config ] || config=.betterleaks.toml;"
        )
    );
    assert!(hooks.contains("--no-banner --config $config"));
    assert!(hooks.contains("command -v betterleaks"));
    assert!(hooks.contains("betterleaks is not installed, so the secret scan was skipped. Install it with: mise install"));
    let mise = content(&contract, ".mise.toml");
    assert!(
        mise.contains(&format!("betterleaks = \"{}\"", tool("betterleaks"))),
        "{mise}"
    );
}

#[test]
fn leaving_betterleaks_out_of_the_scanners_removes_its_job_scripts_seed_hook_step_and_pin() {
    let contract = render(r#"secretScanners = new Listing { "kingfisher" }"#);
    let got = paths(&contract);
    assert!(got.iter().any(|p| p == WORKFLOW));
    assert!(
        !got.iter().any(|p| p.contains("betterleaks")),
        "no betterleaks file: {got:?}"
    );
    let jobs = workflow(&contract)["jobs"].clone();
    assert!(jobs["betterleaks"].is_null());
    assert!(!jobs["kingfisher"].is_null());
    assert!(!shared_hooks(&contract).contains("betterleaks"));
    assert!(!content(&contract, ".mise.toml").contains("betterleaks"));
}

#[test]
fn leaving_kingfisher_out_of_the_scanners_removes_only_its_job() {
    let contract = render(r#"secretScanners = new Listing { "betterleaks" }"#);
    let jobs = workflow(&contract)["jobs"].clone();
    assert!(!jobs["betterleaks"].is_null());
    assert!(jobs["kingfisher"].is_null());
    assert!(shared_hooks(&contract).contains(r#"["betterleaks"] {"#));
}

#[test]
fn the_default_scanners_are_both() {
    let jobs = workflow(&render(
        "secretScanners = new Listing { \"betterleaks\"; \"kingfisher\" }",
    ))["jobs"]
        .clone();
    assert!(!jobs["betterleaks"].is_null() && !jobs["kingfisher"].is_null());
    assert_eq!(
        paths(&render("")),
        paths(&render(
            "secretScanners = new Listing { \"betterleaks\"; \"kingfisher\" }"
        ))
    );
}

fn render_error(options: &str) -> String {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; checksSummary = false; {options} }}\n\
         files {{ ...Builtins.standardFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("secrets.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config).expect_err("an invalid option fails the render")
}

#[test]
fn an_empty_repeated_or_orphaned_scanner_list_is_an_error() {
    assert!(
        render_error("secretScanners = new Listing {}").contains("options.secretScanners is empty")
    );
    assert!(
        render_error(r#"secretScanners = new Listing { "kingfisher"; "kingfisher" }"#)
            .contains("more than once")
    );
    assert!(
        render_error(r#"secretScanners = new Listing { "kingfisher" }; without { "secrets" }"#)
            .contains("options.without leaves out \"secrets\"")
    );
}
