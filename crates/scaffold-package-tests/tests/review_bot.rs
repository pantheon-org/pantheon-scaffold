//! `options.reviewBot` and `options.prAgentProviders`: which pull request review bot is rendered, and how the pr-agent workflow is built from
//! the providers. `auto` is pr-agent unless the runner reports a `.coderabbit.yaml` in the repository.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{content, paths};
use scaffold_package_tests::presence::{eval_config, eval_config_detecting};
use serde_json::Value;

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
    let w = render(&[], "");
    let text = content(&w, WORKFLOW);
    assert!(
        text.contains("vars.PR_AGENT_MODEL || 'openai/deepseek-v4.1-flash'"),
        "{text}"
    );
    assert!(
        text.contains(
            r#"config.fallback_models: '["openai/glm-5.4", "gemini/gemini-3.5-flash", "mistral/mistral-small-2603", "cerebras/gpt-oss-120b"]'"#
        ),
        "{text}"
    );
}

#[test]
fn the_default_opencode_go_provider_passes_its_key_and_its_endpoint() {
    let w = render(&[], "");
    let text = content(&w, WORKFLOW);
    assert!(
        text.contains("OPENAI.KEY: ${{ secrets.OPENCODE_API_KEY }}"),
        "{text}"
    );
    assert!(
        text.contains("OPENAI.API_BASE: https://opencode.ai/inference/go/openai/v1"),
        "{text}"
    );
    assert!(
        text.contains("for name in OPENCODE_API_KEY GEMINI_API_KEY"),
        "the key check lists every secret: {text}"
    );
}

#[test]
fn a_provider_without_an_endpoint_sets_no_api_base() {
    let w = render(&[], &providers(&[("only/one", "ONE_KEY", "ONE_KEY")]));
    assert!(!content(&w, WORKFLOW).contains("API_BASE"));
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
    let w = render(
        &[],
        &providers(&[
            ("b/second", "B_KEY", "B_KEY"),
            ("a/first", "A_KEY", "A_KEY"),
        ]),
    );
    let text = content(&w, WORKFLOW);
    assert!(text.contains("vars.PR_AGENT_MODEL || 'b/second'"), "{text}");
    assert!(
        text.contains(r#"config.fallback_models: '["a/first"]'"#),
        "{text}"
    );
}

#[test]
fn one_provider_has_no_fallbacks() {
    let w = render(&[], &providers(&[("only/one", "ONE_KEY", "ONE_KEY")]));
    let text = content(&w, WORKFLOW);
    assert!(text.contains("vars.PR_AGENT_MODEL || 'only/one'"), "{text}");
    assert!(text.contains("config.fallback_models: '[]'"), "{text}");
    assert!(text.contains("ONE_KEY: ${{ secrets.ONE_KEY }}"), "{text}");
}

#[test]
fn two_models_of_one_provider_share_one_key() {
    let w = render(
        &[],
        &providers(&[("p/big", "P_KEY", "P_KEY"), ("p/small", "P_KEY", "P_KEY")]),
    );
    let text = content(&w, WORKFLOW);
    assert_eq!(
        text.matches("P_KEY: ${{ secrets.P_KEY }}").count(),
        2,
        "once in the key check and once in the action step: {text}"
    );
    assert!(
        text.contains(r#"config.fallback_models: '["p/small"]'"#),
        "{text}"
    );
}

/// The job limit of a rendered workflow and the longest its models can take when a rejection arrives at once, both in seconds. A pull request runs `/describe` and then
/// `/review`, and each tries every model. A setting the workflow does not render counts at the default of pr-agent 0.51.0.
fn limit_and_longest_run(contract: &Value) -> (u64, u64) {
    const COMMANDS: u64 = 2;
    /// pr-agent waits at most this long before it retries a rejected request (`MAX_RETRY_AFTER_SECONDS`).
    const LONGEST_WAIT: u64 = 30;
    let workflow = parse_yaml(content(contract, WORKFLOW)).expect("the workflow is YAML");
    let job = &workflow["jobs"]["pr-agent"];
    let env = &job["steps"]
        .as_array()
        .and_then(|steps| steps.iter().find(|step| step["id"] == "review"))
        .expect("the review step")["env"];
    let setting = |name: &str, default: u64| {
        env[name].as_str().map_or(default, |value| {
            value.parse().expect("the setting is a number")
        })
    };
    let fallbacks: Vec<String> = serde_json::from_str(
        env["config.fallback_models"]
            .as_str()
            .expect("the fallback models"),
    )
    .expect("the fallback models are a JSON list");
    let models = 1 + fallbacks.len() as u64;
    let timed_out_calls = if env["config.retry_same_model_on_timeout"] == "false" {
        1
    } else {
        2
    };
    let one_model = timed_out_calls * setting("config.ai_timeout", 120)
        + setting("config.num_retries", 4) * LONGEST_WAIT;
    let limit = job["timeout-minutes"].as_u64().expect("the job limit") * 60;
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
    let w = render(&[], "");
    let text = content(&w, WORKFLOW);
    assert!(
        text.contains("config.retry_same_model_on_timeout: 'false'"),
        "{text}"
    );
}

#[test]
fn the_workflow_is_advisory_and_runs_for_pull_requests_not_for_their_target() {
    let w = render(&[], "");
    let text = content(&w, WORKFLOW);
    assert!(text.contains("pull_request:"), "{text}");
    assert!(!text.contains("pull_request_target"), "{text}");
    assert!(text.contains("continue-on-error: true"), "{text}");
    assert!(
        text.contains("github_action_config.auto_improve: 'false'")
            || text.contains("github_action_config.auto_improve: \"false\""),
        "{text}"
    );
    assert!(text.contains("cancel-in-progress: true"), "{text}");
    assert!(text.contains("github.event.sender.type != 'Bot'"), "{text}");
    assert!(
        text.contains("github.event.pull_request.head.repo.fork != true"),
        "{text}"
    );
    assert!(
        text.contains("github.event.pull_request.draft != true"),
        "{text}"
    );
}

#[test]
fn the_image_is_pinned_by_a_digest() {
    let w = render(&[], "");
    let text = content(&w, WORKFLOW);
    let uses = text
        .lines()
        .find(|l| l.trim_start().starts_with("uses: docker://"))
        .unwrap_or_else(|| panic!("no docker step: {text}"));
    assert!(
        regex::Regex::new(r"uses: docker://pragent/pr-agent@sha256:[0-9a-f]{64}$")
            .unwrap()
            .is_match(uses.trim()),
        "{uses}"
    );
}

#[test]
fn the_key_check_never_prints_a_key() {
    let w = render(&[], "");
    let text = content(&w, WORKFLOW);
    assert!(
        !text.contains("echo \"$GEMINI") && !text.contains("echo \"${!name}\""),
        "{text}"
    );
    assert!(text.contains("[ -n \"${!name}\" ]"), "{text}");
}

#[test]
fn the_pr_agent_settings_carry_the_review_instructions_and_the_ignore_list() {
    let w = render(&[], "skills = false");
    let toml = content(&w, TOML);
    assert!(
        toml.contains("[pr_reviewer]") && toml.contains("extra_instructions"),
        "{toml}"
    );
    assert!(
        toml.contains("[ignore]")
            && toml.contains(r#"glob = ["target/**", "**/*.lock", "Cargo.lock"]"#),
        "{toml}"
    );
    let w = render(&[], "skills = true");
    assert!(content(&w, TOML).contains(r#""skills/demo-skill/**""#));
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
    let w = render(&[], "");
    let text = content(&w, WORKFLOW);
    assert!(text.contains("primary=OPENCODE_API_KEY"), "{text}");
    assert!(text.contains("elif [ -z \"${!primary}\" ]"), "{text}");
    assert!(
        text.contains("::warning::PR Agent: the primary model's secret $primary is not set"),
        "{text}"
    );
    assert!(!text.contains("echo \"${!primary}\""), "{text}");
}

#[test]
fn the_model_can_be_overridden_by_an_actions_variable() {
    let w = render(&[], "");
    let text = content(&w, WORKFLOW);
    assert!(
        text.contains("config.model: ${{ vars.PR_AGENT_MODEL || 'openai/deepseek-v4.1-flash' }}"),
        "{text}"
    );
    let w = render(&[], &providers(&[("only/one", "ONE_KEY", "ONE_KEY")]));
    assert!(
        content(&w, WORKFLOW).contains("config.model: ${{ vars.PR_AGENT_MODEL || 'only/one' }}"),
        "the fallback is the rendered primary"
    );
}

#[test]
fn the_default_opencode_go_provider_sends_its_session_header() {
    let w = render(&[], "");
    let text = content(&w, WORKFLOW);
    assert!(
        text.contains(
            r#"LITELLM.EXTRA_HEADERS: '{"x-opencode-session": "${{ github.repository }}-pr-${{ github.event.pull_request.number || github.event.issue.number }}"}'"#
        ),
        "{text}"
    );
}

#[test]
fn a_provider_without_headers_sets_no_extra_headers() {
    let w = render(&[], &providers(&[("only/one", "ONE_KEY", "ONE_KEY")]));
    assert!(!content(&w, WORKFLOW).contains("EXTRA_HEADERS"));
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
    let w = render(&[], "");
    let text = content(&w, WORKFLOW);
    assert!(text.contains("config.output_run_details: 'true'"), "{text}");
    assert!(
        text.contains("name: Report the model and provider that answered"),
        "{text}"
    );
    assert!(
        text.contains("run: bash .github/scripts/pr-agent-served-by.sh"),
        "{text}"
    );
    assert!(
        text.contains(
            "PR_AGENT_PRIMARY: ${{ vars.PR_AGENT_MODEL || 'openai/deepseek-v4.1-flash' }}"
        ),
        "the script compares the answer with the primary that was configured, variable included: {text}"
    );
    assert!(
        text.contains("openai/deepseek-v4.1-flash=opencode.ai"),
        "an openai/ model on an apiBase is named by the host of the endpoint: {text}"
    );
    assert!(
        text.contains("gemini/gemini-3.5-flash=gemini"),
        "else by the litellm prefix: {text}"
    );
    assert!(
        text.contains("if: always() && steps.key.outputs.present == 'true'"),
        "{text}"
    );
    assert!(
        text.contains("if: always() && steps.key.outputs.present == 'true'\n      with:"),
        "the checkout must run after a cancelled review, or the report step has no script: {text}"
    );
    let script = content(&w, ".github/scripts/pr-agent-served-by.sh");
    assert!(
        script.contains("::warning::PR Agent: the primary model"),
        "{script}"
    );
}

#[test]
fn the_report_step_is_told_how_the_review_step_ended_and_whether_a_review_was_asked_for() {
    let w = render(&[], "");
    let text = content(&w, WORKFLOW);
    assert!(
        text.contains("id: review\n"),
        "the outcome of a step is read by its id: {text}"
    );
    assert!(
        text.contains("PR_AGENT_OUTCOME: ${{ steps.review.outcome }}"),
        "the outcome, because the conclusion of a continue-on-error step is always success: {text}"
    );
    assert!(
        text.contains(
            "PR_AGENT_REVIEW_REQUESTED: ${{ github.event_name == 'pull_request' || startsWith(github.event.comment.body, '/review') }}"
        ),
        "a comment that asks for no review must not raise the warning: {text}"
    );
    assert_eq!(
        text.matches("continue-on-error: true").count(),
        3,
        "the review, the report and the access issue stay advisory: {text}"
    );
}

#[test]
fn only_a_newer_review_request_cancels_a_running_review() {
    // A comment that asks for no review, and a bot's comment, get a group of their own (#955): the group of a pull
    // request's review is shared only by a run that passes the job's own condition and asks for a review.
    let c = render(&[], "");
    let w = content(&c, WORKFLOW);
    let job = w
        .lines()
        .find_map(|l| l.strip_prefix("    if: "))
        .expect("the job has a condition");
    let group = w
        .lines()
        .find_map(|l| l.strip_prefix("  group: "))
        .expect("the workflow has a concurrency group");
    let review =
        "(github.event_name == 'pull_request' || startsWith(github.event.comment.body, '/review'))";
    assert_eq!(
        group,
        format!(
            "${{{{ github.workflow }}}}-${{{{ github.event.pull_request.number || github.event.issue.number }}}}-${{{{ {job} && {review} && 'review' || github.run_id }}}}"
        )
    );
    assert!(job.contains("github.event.sender.type != 'Bot'"), "{job}");
    assert!(w.contains("  cancel-in-progress: true"), "{w}");
}

const ACCESS_SCRIPT: &str = ".github/scripts/coderabbit-access-issue.sh";
const FIELDS_SCRIPT: &str = ".github/scripts/set-issue-fields.sh";

#[test]
fn the_last_step_files_an_issue_when_coderabbit_still_has_access() {
    let w = render(&[], "");
    let text = content(&w, WORKFLOW);
    let step = text
        .split("    - name: ")
        .last()
        .expect("the workflow has steps");
    assert!(
        step.starts_with("File an issue when CodeRabbit still has access\n"),
        "last, so that CodeRabbit has had time to comment: {text}"
    );
    for line in [
        "if: always() && steps.key.outputs.present == 'true'",
        "continue-on-error: true",
        "PR_NUMBER: ${{ github.event.pull_request.number || github.event.issue.number }}",
        "PRIORITY_FIELD_ID: ${{ vars.PRIORITY_FIELD_ID }}",
        "EFFORT_FIELD_ID: ${{ vars.EFFORT_FIELD_ID }}",
        "run: bash .github/scripts/coderabbit-access-issue.sh",
    ] {
        assert!(step.contains(line), "{line} is missing: {step}");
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
