//! `options.reviewBot` and `options.prAgentProviders`: which pull request review bot is rendered, and how the pr-agent workflow is built from
//! the providers. `auto` is pr-agent unless the runner reports a `.coderabbit.yaml` in the repository.

use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{content, paths};
use scaffold_package_tests::presence::{eval_config, eval_config_detecting};
use scaffold_package_tests::{parse_toml, parse_yaml};
use serde_json::{Value, json};

const WORKFLOW: &str = workflow_path!("pr-agent.yml");
const TOML: &str = ".pr_agent.toml";
const CODERABBIT: &str = ".coderabbit.yaml";

fn has(contract: &Value, path: &str) -> bool {
    paths(contract).iter().any(|p| p == path)
}

fn render(without: &[&str], extra: &str) -> Value {
    eval_config(
        without,
        extra,
        scaffold_package_tests::presence::COMPOSITION,
        "",
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

fn providers(list: &[(&str, &str, &str)]) -> String {
    let entries: Vec<String> = list
        .iter()
        .map(|(m, s, e)| format!("new {{ model = \"{m}\"; secret = \"{s}\"; env = \"{e}\" }}"))
        .collect();
    format!(
        "prAgentProviders = new Listing<Provider> {{ {} }}",
        entries.join("; ")
    )
}

/// The rendered workflow, read by a YAML parser.
fn workflow(contract: &Value) -> Value {
    parse_yaml(content(contract, WORKFLOW)).expect("the workflow is YAML")
}

/// The rendered `.pr_agent.toml`, read by a TOML parser.
fn settings(contract: &Value) -> toml::Table {
    parse_toml(content(contract, TOML))
}

fn steps(workflow: &Value) -> &[Value] {
    workflow["jobs"]["pr-agent"]["steps"]
        .as_array()
        .expect("the job has steps")
}

fn step<'a>(workflow: &'a Value, name: &str) -> &'a Value {
    steps(workflow)
        .iter()
        .find(|step| step["name"] == name)
        .unwrap_or_else(|| panic!("no step {name}: {workflow:#}"))
}

/// The environment of the step that runs pr-agent: the model, the fallbacks, and each provider's key and endpoint.
fn review_env(workflow: &Value) -> &Value {
    &step(workflow, "PR Agent action step")["env"]
}

/// `config.fallback_models` is a JSON list inside a YAML string, so it is parsed twice.
fn fallbacks(workflow: &Value) -> Vec<String> {
    serde_json::from_str(
        review_env(workflow)["config.fallback_models"]
            .as_str()
            .expect("the fallback models"),
    )
    .expect("the fallback models are a JSON list")
}

/// The variables of a step that read a repository secret, with the secret each one reads.
fn secrets_read(env: &Value) -> Vec<(&str, &str)> {
    let mut read: Vec<(&str, &str)> = env
        .as_object()
        .expect("the step has an environment")
        .iter()
        .filter_map(|(name, value)| {
            let secret = value.as_str()?.strip_prefix("${{ secrets.")?;
            Some((name.as_str(), secret.strip_suffix(" }}")?))
        })
        .filter(|(_, secret)| *secret != "GITHUB_TOKEN")
        .collect();
    read.sort_unstable();
    read
}

/// The shell script of the step that checks for a provider key.
fn key_check(workflow: &Value) -> &str {
    step(workflow, "Check for a provider key")["run"]
        .as_str()
        .expect("the key check runs a script")
}

fn error(extra: &str) -> String {
    eval_config(
        &[],
        extra,
        scaffold_package_tests::presence::COMPOSITION,
        "",
    )
    .expect_err("the configuration is refused")
}

#[test]
fn a_repository_that_sets_nothing_gets_pr_agent_and_no_coderabbit_file() {
    let c = render(&[], "");
    assert!(has(&c, WORKFLOW) && has(&c, TOML));
    assert!(!has(&c, CODERABBIT));
}

#[test]
fn reviewbot_coderabbit_renders_the_coderabbit_file_and_nothing_of_pr_agent() {
    let c = render(&[], "reviewBot = \"coderabbit\"");
    assert!(has(&c, CODERABBIT));
    assert!(!has(&c, WORKFLOW) && !has(&c, TOML));
}

#[test]
fn reviewbot_pr_agent_is_pr_agent_even_when_the_repository_has_a_coderabbit_file() {
    let c = eval_config_detecting(true, "reviewBot = \"pr-agent\"").unwrap();
    assert!(has(&c, WORKFLOW) && !has(&c, CODERABBIT));
}

#[test]
fn auto_keeps_coderabbit_where_the_repository_already_has_the_file() {
    let c = eval_config_detecting(true, "").unwrap();
    assert!(has(&c, CODERABBIT));
    assert!(!has(&c, WORKFLOW) && !has(&c, TOML));
}

#[test]
fn auto_is_pr_agent_where_the_repository_has_no_coderabbit_file() {
    let c = eval_config_detecting(false, "").unwrap();
    assert!(has(&c, WORKFLOW) && !has(&c, CODERABBIT));
}

#[test]
fn leaving_out_the_chosen_bot_renders_no_bot() {
    let c = render(&["pr-agent"], "");
    assert!(!has(&c, WORKFLOW) && !has(&c, TOML) && !has(&c, CODERABBIT));
    let c = render(&["coderabbit"], "reviewBot = \"coderabbit\"");
    assert!(!has(&c, WORKFLOW) && !has(&c, TOML) && !has(&c, CODERABBIT));
}

#[test]
fn an_unknown_reviewbot_is_refused() {
    assert!(error("reviewBot = \"coderabbit \"").contains("reviewBot"));
}

#[test]
fn the_default_providers_are_two_opencode_go_models_then_three_fallbacks_in_order() {
    let w = workflow(&render(&[], ""));
    assert_eq!(
        review_env(&w)["config.model"],
        "${{ vars.PR_AGENT_MODEL || 'openai/deepseek-v4.1-flash' }}"
    );
    assert_eq!(
        fallbacks(&w),
        [
            "openai/glm-5.4",
            "gemini/gemini-3.5-flash",
            "mistral/mistral-small-2603",
            "cerebras/gpt-oss-120b",
        ]
    );
}

#[test]
fn the_default_opencode_go_provider_passes_its_key_and_its_endpoint() {
    let w = workflow(&render(&[], ""));
    let env = review_env(&w);
    assert_eq!(env["OPENAI.KEY"], "${{ secrets.OPENCODE_API_KEY }}");
    assert_eq!(
        env["OPENAI.API_BASE"],
        "https://opencode.ai/inference/go/openai/v1"
    );
    assert_eq!(
        secrets_read(env),
        [
            ("CEREBRAS_API_KEY", "CEREBRAS_API_KEY"),
            ("GOOGLE_AI_STUDIO.GEMINI_API_KEY", "GEMINI_API_KEY"),
            ("MISTRAL.KEY", "MISTRAL_API_KEY"),
            ("OPENAI.KEY", "OPENCODE_API_KEY"),
        ]
    );
    let listed = "for name in OPENCODE_API_KEY GEMINI_API_KEY MISTRAL_API_KEY CEREBRAS_API_KEY; do";
    assert!(
        key_check(&w).contains(listed),
        "the key check lists every secret: {}",
        key_check(&w)
    );
}

#[test]
fn a_provider_without_an_endpoint_sets_no_api_base() {
    let w = workflow(&render(
        &[],
        &providers(&[("only/one", "ONE_KEY", "ONE_KEY")]),
    ));
    let env = review_env(&w).as_object().expect("an environment");
    assert!(
        !env.keys().any(|name| name.ends_with("API_BASE")),
        "{env:?}"
    );
}

#[test]
fn the_endpoint_is_checked() {
    let with = |model: &str, base: &str| {
        error(&format!(
            "prAgentProviders = new Listing<Provider> {{ new {{ model = \"{model}\"; secret = \"K\"; env = \"OPENAI.KEY\"; apiBase = \"{base}\" }} }}"
        ))
    };
    let m = with("openai/x", "http://example.com/v1");
    assert!(m.contains("apiBase") && m.contains("https"), "{m}");
    let m = with("openai/x", "https://exa mple.com");
    assert!(m.contains("apiBase") && m.contains("plain"), "{m}");
    let m = with("gemini/x", "https://example.com/v1");
    assert!(m.contains("apiBase") && m.contains("openai/"), "{m}");
    let m = error(
        r#"prAgentProviders = new Listing<Provider> {
            new { model = "openai/a"; secret = "A_KEY"; env = "OPENAI.KEY"; apiBase = "https://a.example/v1" }
            new { model = "openai/b"; secret = "A_KEY"; env = "OPENAI.KEY"; apiBase = "https://b.example/v1" }
        }"#,
    );
    assert!(
        m.contains("apiBase") && m.contains("shared OpenAI endpoint"),
        "{m}"
    );
}

#[test]
fn the_order_of_the_providers_is_the_order_of_fallback() {
    let w = workflow(&render(
        &[],
        &providers(&[
            ("b/second", "B_KEY", "B_KEY"),
            ("a/first", "A_KEY", "A_KEY"),
        ]),
    ));
    assert_eq!(
        review_env(&w)["config.model"],
        "${{ vars.PR_AGENT_MODEL || 'b/second' }}"
    );
    assert_eq!(fallbacks(&w), ["a/first"]);
    assert!(
        key_check(&w).contains("primary=B_KEY\n"),
        "{}",
        key_check(&w)
    );
}

#[test]
fn one_provider_has_no_fallbacks() {
    let w = workflow(&render(
        &[],
        &providers(&[("only/one", "ONE_KEY", "ONE_KEY")]),
    ));
    assert_eq!(
        review_env(&w)["config.model"],
        "${{ vars.PR_AGENT_MODEL || 'only/one' }}"
    );
    assert!(fallbacks(&w).is_empty());
    assert_eq!(secrets_read(review_env(&w)), [("ONE_KEY", "ONE_KEY")]);
}

#[test]
fn two_models_of_one_provider_share_one_key() {
    let w = workflow(&render(
        &[],
        &providers(&[("p/big", "P_KEY", "P_KEY"), ("p/small", "P_KEY", "P_KEY")]),
    ));
    assert_eq!(fallbacks(&w), ["p/small"]);
    assert_eq!(secrets_read(review_env(&w)), [("P_KEY", "P_KEY")]);
    assert_eq!(
        secrets_read(&step(&w, "Check for a provider key")["env"]),
        [("P_KEY", "P_KEY")]
    );
    assert!(
        key_check(&w).contains("for name in P_KEY; do"),
        "{}",
        key_check(&w)
    );
}

/// The job limit of a rendered workflow and the longest its models can take when a rejection arrives at once, both in seconds. A pull request runs `/describe` and then
/// `/review`, and each tries every model. A setting the workflow does not render counts at the default of pr-agent 0.51.0.
fn limit_and_longest_run(contract: &Value) -> (u64, u64) {
    const COMMANDS: u64 = 2;
    /// pr-agent waits at most this long before it retries a rejected request (`MAX_RETRY_AFTER_SECONDS`).
    const LONGEST_WAIT: u64 = 30;
    let workflow = workflow(contract);
    let env = review_env(&workflow);
    let setting = |name: &str, default: u64| {
        env[name].as_str().map_or(default, |value| {
            value.parse().expect("the setting is a number")
        })
    };
    let models = 1 + fallbacks(&workflow).len() as u64;
    let timed_out_calls = if env["config.retry_same_model_on_timeout"] == "false" {
        1
    } else {
        2
    };
    let one_model = timed_out_calls * setting("config.ai_timeout", 120)
        + setting("config.num_retries", 4) * LONGEST_WAIT;
    let limit = workflow["jobs"]["pr-agent"]["timeout-minutes"]
        .as_u64()
        .expect("the job limit")
        * 60;
    (limit, COMMANDS * models * one_model)
}

#[test]
fn the_job_limit_is_longer_than_every_model_can_take() {
    for (models, minutes, extra) in [
        (5, 45, String::new()),
        (1, 13, providers(&[("only/one", "ONE_KEY", "ONE_KEY")])),
    ] {
        let (limit, longest) = limit_and_longest_run(&render(&[], &extra));
        assert_eq!(limit, minutes * 60, "the limit follows {models} models");
        assert!(
            limit > longest,
            "{models} models can take {longest} s and the job stops after {limit} s"
        );
    }
}

#[test]
fn a_model_that_times_out_is_not_tried_again() {
    let w = workflow(&render(&[], ""));
    assert_eq!(
        review_env(&w)["config.retry_same_model_on_timeout"],
        "false"
    );
}

#[test]
fn the_workflow_is_advisory_and_runs_for_pull_requests_not_for_their_target() {
    let w = workflow(&render(&[], ""));
    assert!(w["on"]["pull_request"].is_object(), "{w:#}");
    assert!(w["on"].get("pull_request_target").is_none(), "{w:#}");
    assert_eq!(
        step(&w, "PR Agent action step")["continue-on-error"],
        json!(true)
    );
    assert_eq!(review_env(&w)["github_action_config.auto_improve"], "false");
    assert_eq!(w["concurrency"]["cancel-in-progress"], json!(true));
    let job = w["jobs"]["pr-agent"]["if"]
        .as_str()
        .expect("the job has a condition");
    for condition in [
        "github.event.sender.type != 'Bot'",
        "github.event.pull_request.head.repo.fork != true",
        "github.event.pull_request.draft != true",
    ] {
        assert!(job.contains(condition), "{condition} is missing: {job}");
    }
}

#[test]
fn the_image_is_pinned_by_a_digest() {
    let w = workflow(&render(&[], ""));
    let uses = step(&w, "PR Agent action step")["uses"]
        .as_str()
        .expect("a docker step");
    assert!(
        regex::Regex::new(r"^docker://pragent/pr-agent@sha256:[0-9a-f]{64}$")
            .unwrap()
            .is_match(uses),
        "{uses}"
    );
}

#[test]
fn the_key_check_never_prints_a_key() {
    let w = workflow(&render(&[], ""));
    let script = key_check(&w);
    assert!(
        !script.contains("echo \"$GEMINI") && !script.contains("echo \"${!name}\""),
        "{script}"
    );
    assert!(script.contains("[ -n \"${!name}\" ]"), "{script}");
}

#[test]
fn the_pr_agent_settings_carry_the_review_instructions_and_the_ignore_list() {
    let plain = settings(&render(&[], "skills = false"));
    let instructions = plain["pr_reviewer"]["extra_instructions"]
        .as_str()
        .expect("the review instructions");
    assert!(
        instructions.contains("pinned by commit SHA"),
        "{instructions}"
    );
    let base: Vec<toml::Value> = ["target/**", "**/*.lock", "Cargo.lock"]
        .map(toml::Value::from)
        .to_vec();
    assert_eq!(plain["ignore"]["glob"].as_array(), Some(&base));
    let with_skills = settings(&render(&[], "skills = true"));
    let globs = with_skills["ignore"]["glob"]
        .as_array()
        .expect("the ignore globs");
    let mut expected = vec![toml::Value::from("skills/demo-skill/**")];
    expected.extend(base);
    assert_eq!(globs, &expected);
}

#[test]
fn pr_agent_is_not_told_to_report_an_expect_that_names_an_invariant() {
    let plain = settings(&render(&[], ""));
    let instructions = plain["pr_reviewer"]["extra_instructions"]
        .as_str()
        .expect("the review instructions");
    let words = instructions
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        words.contains(
            "An expect whose message names an invariant the code guarantees is not a finding; \
             one that input, a file or a command can reach is."
        ),
        "{instructions}"
    );
}

#[test]
fn the_providers_are_checked() {
    let refused = |extra: String, needle: &str| {
        let message = error(&extra);
        assert!(message.contains(needle), "{needle} not in {message}");
    };
    refused(
        "prAgentProviders = new Listing<Provider> {}".into(),
        "is empty",
    );
    refused(
        providers(&[("a/x", "lower_case", "A")]),
        "not a secret name",
    );
    refused(
        providers(&[("a/x", "A_KEY", "has space")]),
        "not a variable name",
    );
    refused(
        providers(&[("a/x\\\"y", "A_KEY", "A_KEY")]),
        "not a plain model id",
    );
    refused(
        providers(&[("a/x", "A_KEY", "A_KEY"), ("a/x", "A_KEY", "A_KEY")]),
        "same model twice",
    );
    refused(
        providers(&[("a/x", "A_KEY", "SHARED"), ("a/y", "B_KEY", "SHARED")]),
        "one env to two different secrets",
    );
}

#[test]
fn the_comment_trigger_is_ignored_by_zizmor_with_the_reason_on_the_on_line() {
    let w = render(&[], "");
    let text = content(&w, WORKFLOW);
    let on_line = text
        .lines()
        .find(|l| l.starts_with("'on':"))
        .unwrap_or_else(|| panic!("no on: line: {text}"));
    assert!(
        on_line.contains("zizmor: ignore[dangerous-triggers]"),
        "{on_line}"
    );
    assert!(
        on_line.contains("checks out no pull request code"),
        "{on_line}"
    );
}

#[test]
fn the_key_check_warns_when_the_primary_secret_is_missing() {
    let w = workflow(&render(&[], ""));
    let script = key_check(&w);
    assert!(script.contains("primary=OPENCODE_API_KEY\n"), "{script}");
    assert!(script.contains("elif [ -z \"${!primary}\" ]"), "{script}");
    assert!(
        script.contains("::warning::PR Agent: the primary model's secret $primary is not set"),
        "{script}"
    );
    assert!(!script.contains("echo \"${!primary}\""), "{script}");
}

#[test]
fn the_model_can_be_overridden_by_an_actions_variable() {
    let w = workflow(&render(&[], ""));
    assert_eq!(
        review_env(&w)["config.model"],
        "${{ vars.PR_AGENT_MODEL || 'openai/deepseek-v4.1-flash' }}"
    );
    let w = workflow(&render(
        &[],
        &providers(&[("only/one", "ONE_KEY", "ONE_KEY")]),
    ));
    assert_eq!(
        review_env(&w)["config.model"],
        "${{ vars.PR_AGENT_MODEL || 'only/one' }}",
        "the fallback is the rendered primary"
    );
}

#[test]
fn the_default_opencode_go_provider_sends_its_session_header() {
    let w = workflow(&render(&[], ""));
    let headers: Value = serde_json::from_str(
        review_env(&w)["LITELLM.EXTRA_HEADERS"]
            .as_str()
            .expect("the extra headers"),
    )
    .expect("the extra headers are a JSON object");
    assert_eq!(
        headers,
        json!({"x-opencode-session": "${{ github.repository }}-pr-${{ github.event.pull_request.number || github.event.issue.number }}"})
    );
}

#[test]
fn a_provider_without_headers_sets_no_extra_headers() {
    let w = workflow(&render(
        &[],
        &providers(&[("only/one", "ONE_KEY", "ONE_KEY")]),
    ));
    assert!(review_env(&w).get("LITELLM.EXTRA_HEADERS").is_none());
}

#[test]
fn the_extra_headers_are_checked() {
    let with = |name: &str, value: &str| {
        error(&format!(
            "prAgentProviders = new Listing<Provider> {{ new {{ model = \"a/x\"; secret = \"K\"; env = \"K\"; extraHeaders = new Mapping {{ [\"{name}\"] = \"{value}\" }} }} }}"
        ))
    };
    let m = with("bad name", "v");
    assert!(
        m.contains("extraHeaders") && m.contains("header name"),
        "{m}"
    );
    let m = with("x-ok", "has'quote");
    assert!(
        m.contains("extraHeaders") && m.contains("header value"),
        "{m}"
    );
    let m = error(
        r#"prAgentProviders = new Listing<Provider> {
            new { model = "a/x"; secret = "A_KEY"; env = "A_KEY"; extraHeaders = new Mapping { ["x-a"] = "1" } }
            new { model = "b/y"; secret = "B_KEY"; env = "B_KEY"; extraHeaders = new Mapping { ["x-a"] = "2" } }
        }"#,
    );
    assert!(m.contains("extraHeaders") && m.contains("shared"), "{m}");
}

#[test]
fn every_comment_says_which_model_and_provider_answered() {
    let c = render(&[], "");
    let w = workflow(&c);
    assert_eq!(review_env(&w)["config.output_run_details"], "true");
    let report = step(&w, "Report the model and provider that answered");
    assert_eq!(report["run"], "bash .github/scripts/pr-agent-served-by.sh");
    assert_eq!(
        report["env"]["PR_AGENT_PRIMARY"],
        "${{ vars.PR_AGENT_MODEL || 'openai/deepseek-v4.1-flash' }}",
        "the script compares the answer with the primary that was configured, variable included"
    );
    // An openai/ model on an apiBase is named by the host of the endpoint, and any other by its litellm prefix.
    assert_eq!(
        report["env"]["PR_AGENT_PROVIDERS"],
        "openai/deepseek-v4.1-flash=opencode.ai openai/glm-5.4=opencode.ai gemini/gemini-3.5-flash=gemini mistral/mistral-small-2603=mistral cerebras/gpt-oss-120b=cerebras"
    );
    assert_eq!(
        report["if"],
        "always() && steps.key.outputs.present == 'true'"
    );
    assert_eq!(
        step(&w, "Checkout scripts")["if"],
        "always() && steps.key.outputs.present == 'true'",
        "the checkout must run after a cancelled review, or the report step has no script"
    );
    let script = content(&c, ".github/scripts/pr-agent-served-by.sh");
    assert!(
        script.contains("::warning::PR Agent: the primary model"),
        "{script}"
    );
}

#[test]
fn the_report_step_is_told_how_the_review_step_ended_and_whether_a_review_was_asked_for() {
    let w = workflow(&render(&[], ""));
    assert_eq!(
        step(&w, "PR Agent action step")["id"],
        "review",
        "the outcome of a step is read by its id"
    );
    let env = &step(&w, "Report the model and provider that answered")["env"];
    assert_eq!(
        env["PR_AGENT_OUTCOME"], "${{ steps.review.outcome }}",
        "the outcome, because the conclusion of a continue-on-error step is always success"
    );
    assert_eq!(
        env["PR_AGENT_REVIEW_REQUESTED"],
        "${{ github.event_name == 'pull_request' || startsWith(github.event.comment.body, '/review') }}",
        "a comment that asks for no review must not raise the warning"
    );
    let advisory = steps(&w)
        .iter()
        .filter(|step| step["continue-on-error"] == true)
        .count();
    assert_eq!(
        advisory, 3,
        "the review, the report and the access issue stay advisory"
    );
}

#[test]
fn only_a_newer_review_request_cancels_a_running_review() {
    // A comment that asks for no review, and a bot's comment, get a group of their own (#955): the group of a pull
    // request's review is shared only by a run that passes the job's own condition and asks for a review.
    let w = workflow(&render(&[], ""));
    let job = w["jobs"]["pr-agent"]["if"]
        .as_str()
        .expect("the job has a condition");
    let review =
        "(github.event_name == 'pull_request' || startsWith(github.event.comment.body, '/review'))";
    assert_eq!(
        w["concurrency"]["group"],
        format!(
            "${{{{ github.workflow }}}}-${{{{ github.event.pull_request.number || github.event.issue.number }}}}-${{{{ {job} && {review} && 'review' || github.run_id }}}}"
        )
    );
    assert!(job.contains("github.event.sender.type != 'Bot'"), "{job}");
    assert_eq!(w["concurrency"]["cancel-in-progress"], json!(true));
}

const ACCESS_SCRIPT: &str = ".github/scripts/coderabbit-access-issue.sh";
const FIELDS_SCRIPT: &str = ".github/scripts/set-issue-fields.sh";

#[test]
fn the_last_step_files_an_issue_when_coderabbit_still_has_access() {
    let w = workflow(&render(&[], ""));
    let last = steps(&w).last().expect("the workflow has steps");
    assert_eq!(
        last["name"], "File an issue when CodeRabbit still has access",
        "last, so that CodeRabbit has had time to comment"
    );
    assert_eq!(
        last["if"],
        "always() && steps.key.outputs.present == 'true'"
    );
    assert_eq!(last["continue-on-error"], json!(true));
    assert_eq!(
        last["run"],
        "bash .github/scripts/coderabbit-access-issue.sh"
    );
    for (name, value) in [
        (
            "PR_NUMBER",
            "${{ github.event.pull_request.number || github.event.issue.number }}",
        ),
        ("PRIORITY_FIELD_ID", "${{ vars.PRIORITY_FIELD_ID }}"),
        ("EFFORT_FIELD_ID", "${{ vars.EFFORT_FIELD_ID }}"),
    ] {
        assert_eq!(last["env"][name], value, "{name}");
    }
}

#[test]
fn the_access_script_comes_with_the_script_it_calls_and_goes_with_the_bot() {
    let without_cargo_deny = render(&["cargo-deny", "rust-ci"], "");
    assert!(has(&without_cargo_deny, ACCESS_SCRIPT));
    assert!(
        has(&without_cargo_deny, FIELDS_SCRIPT),
        "the access script calls it, so it does not depend on cargo-deny"
    );
    for w in [
        render(&["pr-agent"], ""),
        render(&[], "reviewBot = \"coderabbit\""),
    ] {
        assert!(!has(&w, ACCESS_SCRIPT));
        assert!(has(&w, FIELDS_SCRIPT), "cargo-deny still calls it");
    }
    let neither = render(&["pr-agent", "cargo-deny", "rust-ci"], "");
    assert!(!has(&neither, FIELDS_SCRIPT));
}

#[test]
fn the_report_script_is_left_out_with_the_workflow() {
    let w = render(&["pr-agent"], "");
    assert!(!has(&w, ".github/scripts/pr-agent-served-by.sh"));
    let w = render(&[], "reviewBot = \"coderabbit\"");
    assert!(!has(&w, ".github/scripts/pr-agent-served-by.sh"));
}
