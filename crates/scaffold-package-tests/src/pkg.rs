//! The package under test: where it is, how a config is evaluated against it, and the few helpers the tests share.

use scaffold_core::paths::WORKFLOWS_PREFIX;
use std::path::{Path, PathBuf};

use regex::Regex;
use serde_json::Value;

use scaffold_core::contract::parse_contract;
use scaffold_core::pkl::{EvalOptions, eval_contract_json};

/// The root of the repository.
///
/// # Panics
///
/// Panics when the repository root cannot be found or canonicalized.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the repository root exists")
}

/// Text of a file, named from the root of the repository.
///
/// # Panics
///
/// Panics when the file cannot be read.
pub fn read(rel: &str) -> String {
    let path = root().join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The `scaffold.pkl` of a fixture.
pub fn fixture(name: &str) -> PathBuf {
    root()
        .join("crates/scaffold-package-tests/fixtures")
        .join(name)
        .join("scaffold.pkl")
}

/// The contract of a config, as `pantheon-scaffold contract --json` prints it: evaluated with the core library, with the package in
/// `pkl/` allowed as a local package, then parsed, which renders the files that are templates, and serialized again. The error is the
/// message of the runner.
///
/// # Errors
///
/// Returns the runner's error when the config cannot be evaluated, or when its contract cannot be parsed or serialized.
pub fn eval(config: &Path) -> Result<Value, String> {
    eval_detecting(config, false)
}

/// `eval`, with the answer the runner gives to "does the repository have a .coderabbit.yaml?". The tests do not ask the checkout, which has one
/// until it renders pr-agent.
///
/// # Errors
///
/// Returns the runner's error when the config cannot be evaluated, or when its contract cannot be parsed or serialized.
pub fn eval_detecting(config: &Path, coderabbit_yaml: bool) -> Result<Value, String> {
    eval_with(config, coderabbit_yaml, "")
}

/// `eval`, with both answers the runner gives about the repository: whether it has a `.coderabbit.yaml`, and which Renovate configuration file it
/// has (`""` for none). The checkout is never asked: it has a Renovate file of its own.
///
/// # Errors
///
/// Returns the runner's error when the config cannot be evaluated, or when its contract cannot be parsed or serialized.
pub fn eval_with(
    config: &Path,
    coderabbit_yaml: bool,
    renovate_config: &str,
) -> Result<Value, String> {
    let opts = EvalOptions {
        allow_files_under: vec![root().join("pkl")],
        coderabbit_yaml: Some(coderabbit_yaml),
        renovate_config: Some(renovate_config.to_owned()),
        workflow_files: Some(Vec::new()),
        ..EvalOptions::default()
    };
    let json = eval_contract_json(config, &root(), &opts).map_err(|e| e.to_string())?;
    let contract = parse_contract(&json).map_err(|e| e.to_string())?;
    serde_json::to_value(&contract).map_err(|e| e.to_string())
}

/// `eval`, with the runner reporting these workflow files in the repository, which `dependabotGithubActions = "auto"` reads.
///
/// # Errors
///
/// Returns the runner's error when the config cannot be evaluated, or when its contract cannot be parsed or serialized.
pub fn eval_with_workflows(config: &Path, workflows: &[&str]) -> Result<Value, String> {
    let opts = EvalOptions {
        allow_files_under: vec![root().join("pkl")],
        coderabbit_yaml: Some(false),
        renovate_config: Some(String::new()),
        workflow_files: Some(workflows.iter().map(|w| (*w).to_owned()).collect()),
        ..EvalOptions::default()
    };
    let json = eval_contract_json(config, &root(), &opts).map_err(|e| e.to_string())?;
    let contract = parse_contract(&json).map_err(|e| e.to_string())?;
    serde_json::to_value(&contract).map_err(|e| e.to_string())
}

/// The contract of a config before `parse_contract` renders the templates, as pkl prints it. A template file carries
/// `template` and `context` and no `content`; a content file carries `content` and neither.
///
/// # Errors
/// Returns the runner's error when the config cannot be evaluated or pkl does not print JSON.
pub fn raw_eval(config: &Path) -> Result<Value, String> {
    let opts = EvalOptions {
        allow_files_under: vec![root().join("pkl")],
        coderabbit_yaml: Some(false),
        renovate_config: Some(String::new()),
        workflow_files: Some(Vec::new()),
        ..EvalOptions::default()
    };
    eval_contract_json(config, &root(), &opts).map_err(|e| e.to_string())
}

/// Where the package renders the workflow with this key, read from `pkl/WorkflowNames.pkl` (ADR-0084). A key the table does not hold is
/// its own file name.
///
/// # Panics
///
/// Never panics; the regular expression is a fixed valid pattern.
pub fn workflow_path(key: &str) -> String {
    let table = read("pkl/WorkflowNames.pkl");
    let entry = Regex::new(&format!(
        r#""{}", new Entry \{{ file = "([^"]+)""#,
        regex::escape(key)
    ))
    .expect("valid");
    let file = entry
        .captures(&table)
        .map_or_else(|| key.to_owned(), |c| c[1].to_owned());
    format!("{WORKFLOWS_PREFIX}{file}.yml")
}

/// `text` with the grouped workflow names of ADR-0084 put back: its `name:` line and every `<file>.yml` it mentions, for a
/// comparison with a pinned upstream copy, which predates them.
///
/// # Panics
///
/// Never panics; the regular expressions are fixed valid patterns.
pub fn ungrouped(text: &str) -> String {
    let table = read("pkl/WorkflowNames.pkl");
    let entry = Regex::new(
        r#""([^"]+)", new Entry \{ file = "([^"]+)"; name = "([^"]+)"; formerName = "([^"]+)""#,
    )
    .expect("valid");
    let mut text = text.to_owned();
    for found in entry.captures_iter(&table) {
        let (key, file, name, former) = (&found[1], &found[2], &found[3], &found[4]);
        let line = Regex::new(&format!(r"(?m)^name: '?{}'?$", regex::escape(name))).expect("valid");
        text = line
            .replace(&text, regex::NoExpand(&format!("name: {former}")))
            .into_owned();
        text = text.replace(&format!("{file}.yml"), &format!("{key}.yml"));
    }
    for (now, pinned) in REWORDED {
        text = text.replace(now, pinned);
    }
    text
}

/// Comments that named a workflow file the merged layout does not render, and now name the job (#1037). A longer wording comes
/// before a shorter one it contains.
const REWORDED: [(&str, &str); 6] = [
    ("(the zizmor job)", "(zizmor.yml)"),
    ("(the Rust CI cargo cache)", "(rust-ci.yml)"),
    (
        "for the zizmor job.",
        "for the zizmor workflow (.github/workflows/zizmor.yml).",
    ),
    (
        "# CI (the agnix job) fails",
        "# CI (.github/workflows/agnix.yml) fails",
    ),
    (
        "# Run by the agnix job from the workspace root.",
        "# Run by .github/workflows/agnix.yml from the workspace root.",
    ),
    ("(the agnix job)", "(agnix.yml)"),
];

/// The files of a contract, by path, in the order the contract has them.
///
/// # Panics
///
/// Panics when the contract has no `files` list or a file has no `path` string.
pub fn paths(contract: &Value) -> Vec<String> {
    contract["files"]
        .as_array()
        .expect("a contract has files")
        .iter()
        .map(|f| f["path"].as_str().expect("a file has a path").to_owned())
        .collect()
}

/// The file of a contract with this path.
///
/// # Panics
///
/// Panics when the contract has no `files` list or no file with `path`.
pub fn file<'a>(contract: &'a Value, path: &str) -> &'a Value {
    contract["files"]
        .as_array()
        .expect("a contract has files")
        .iter()
        .find(|f| f["path"] == path)
        .unwrap_or_else(|| panic!("the contract has no file {path}"))
}

/// Replaces the commit of every pinned action with a marker, so a pin moving to a newer release does not break a comparison with a pinned
/// upstream copy.
///
/// # Panics
///
/// Never panics; the regular expression is a fixed valid pattern.
pub fn unpin(text: &str) -> String {
    Regex::new(r"@[0-9a-f]{40}\b")
        .expect("valid")
        .replace_all(text, "@<pin>")
        .into_owned()
}

/// The one step `rust-ci` renders that the frozen pantheon-adr copy does not have: the cargo cache of issue #234. A comparison with the pinned copy
/// removes it first; `rust_ci_caches_cargo_right_after_the_toolchain_install` (tests/builtins.rs) pins where it sits and what it is. The version
/// comment is optional because a contract has none and a rendered file has one. A text without the step is returned unchanged.
///
/// # Panics
///
/// Never panics; the regular expression is a fixed valid pattern.
pub fn without_cargo_cache_step(text: &str) -> String {
    Regex::new(
        r"(?m)^[ ]*- name: Cache cargo\n[ ]*uses: Swatinem/rust-cache@[0-9a-f]{40}(?: # v\S+)?\n",
    )
    .expect("valid")
    .replace(text, "")
    .into_owned()
}

/// The retrying download of issue #514, which the frozen copy of `agnix.yml` does not have: its install step makes one `curl` call. A
/// comparison with the pinned copy puts that call back first; `tests/shell/tool-download.bats` pins what the retry does. A text without it
/// is returned unchanged.
///
/// # Panics
///
/// Never panics; the regular expression is a fixed valid pattern.
pub fn without_download_retry(text: &str) -> String {
    Regex::new(
        r#"(?m)^([ ]*)url="(\S+)"\n[ ]*status="\$\(curl .*\n[ ]*-o "(\S+)" "\$url"\)" \|\| \{\n[ ]*echo "::error::.*\n[ ]*exit 1\n[ ]*\}\n"#,
    )
    .expect("valid")
    .replace(text, "${1}curl -fsSL -o \"${3}\" \\\n${1}  \"${2}\"\n")
    .into_owned()
}

/// The `Cache cargo-deny` step of issue #342, which the frozen pantheon-adr copy of `cargo-deny.yml` does not have. A comparison with the pinned
/// copy takes it out first; `cargo_deny_caches_the_binary_under_its_version_before_the_check` (tests/builtins.rs) pins what it is. A text
/// without it is returned unchanged.
///
/// # Panics
///
/// Never panics; the regular expression is a fixed valid pattern.
pub fn without_cargo_deny_cache_step(text: &str) -> String {
    Regex::new(
        r"(?m)^[ ]*- name: Cache cargo-deny\n[ ]*uses: actions/cache@[0-9a-f]{40}(?: # v\S+)?\n[ ]*with:\n(?:[ ]+(?:path|key): .*\n){2}\n?",
    )
    .expect("valid")
    .replace(text, "")
    .into_owned()
}

/// What `cargo-deny.yml` has that the frozen pantheon-adr copy does not: the advisory report of issue #423, a second job for the schedule
/// and a manual run, and the event condition that keeps the first job to pull requests and pushes. A text without them is returned
/// unchanged.
///
/// # Panics
///
/// Never panics; the regular expressions are fixed valid patterns.
pub fn without_cargo_deny_advisory_report(text: &str) -> String {
    // The advisory job is the last of the file, so everything from its key on is its own.
    let text = match text.find("\n  advisories:\n") {
        Some(start) => format!("{}\n", &text[..start]),
        None => text.to_owned(),
    };
    let event = r"github\.event_name == 'pull_request' \|\| github\.event_name == 'push'";
    let text = Regex::new(&format!(r"(?m)^    if: {event}\n"))
        .expect("valid")
        .replace(&text, "");
    Regex::new(&format!(r" && \({event}\)"))
        .expect("valid")
        .replace(&text, "")
        .into_owned()
}

/// What `release-automerge` renders that the frozen pantheon-adr copy does not have: the checks gate of issue #232, the main `ci` gate of
/// issue #523 (the job's read permissions, including `actions: read`, its 30-minute timeout and `CHECKS_TOKEN`), and the release type
/// files of the file guard of issue #348 (`RELEASE_TYPE_FILES`), and the workflow names of #1062 (`EXTRA_CI_WORKFLOWS`). A comparison with the pinned copy takes them out first;
/// `release_automerge_reads_the_checks_with_the_workflow_token_and_has_time_to_wait_for_them` and
/// `release_automerge_passes_the_files_of_the_rust_release_type_to_the_file_guard` (tests/release_builtins.rs) pin what they are. A text without them
/// is returned unchanged.
///
/// # Panics
///
/// Never panics; the regular expressions are fixed valid patterns.
pub fn without_release_checks_gate(text: &str) -> String {
    let text = Regex::new(
        r"(?m)^([ ]*)permissions:\n[ ]*contents: read\n[ ]*checks: read\n[ ]*statuses: read\n[ ]*pull-requests: read\n[ ]*actions: read\n([ ]*)timeout-minutes: 30\n",
    )
    .expect("valid")
    .replace(text, "${2}timeout-minutes: 5\n");
    let text = Regex::new(r"(?m)^[ ]*CHECKS_TOKEN: \$\{\{ github\.token \}\}\n?")
        .expect("valid")
        .replace(&text, "");
    Regex::new(r"(?m)^[ ]*(?:RELEASE_TYPE_FILES|EXTRA_CI_WORKFLOWS): .*\n?")
        .expect("valid")
        .replace_all(&text, "")
        .into_owned()
}

/// A rendered file with the `.github/` configuration paths written as the root paths the pinned upstream copies use (#388,
/// #389).
#[must_use]
pub fn with_root_config_paths(text: &str) -> String {
    [
        (
            ".github/release-please-config.json",
            "release-please-config.json",
        ),
        (
            ".github/release-please-manifest.json",
            ".release-please-manifest.json",
        ),
        (".github/plumber.yaml", ".plumber.yaml"),
    ]
    .iter()
    .fold(text.to_owned(), |text, (moved, root)| {
        text.replace(moved, root)
    })
}

/// A workflow with the changed-path policy removed: its `changes` classifier job, the `needs: [changes]` each gated job gains, and the
/// job-level `if:` condition that reads the classifier outputs (an existing `if:` is kept). The pinned upstream copies predate the policy,
/// so the comparison tests strip it first; `tests/workflow_path_policy.rs` pins the policy itself.
///
/// # Panics
///
/// Panics when a gated `if:` is not in the shape `PathPolicy.gateJob` renders.
pub fn without_path_policy(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut in_changes = false;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if line == "  changes:" {
            in_changes = true;
            i += 1;
            continue;
        }
        if in_changes {
            let starts_job =
                line.starts_with("  ") && !line.starts_with("    ") && !line.trim().is_empty();
            if !starts_job {
                i += 1;
                continue;
            }
            in_changes = false;
        }
        if line == "    needs:" {
            let mut j = i + 1;
            let mut items: Vec<&str> = Vec::new();
            while j < lines.len() && lines[j].starts_with("    - ") {
                items.push(lines[j]);
                j += 1;
            }
            if items.iter().any(|x| x.trim() == "- changes") {
                let rest: Vec<&str> = items
                    .into_iter()
                    .filter(|x| x.trim() != "- changes")
                    .collect();
                if !rest.is_empty() {
                    out.push("    needs:".to_owned());
                    out.extend(rest.into_iter().map(str::to_owned));
                }
                i = j;
                continue;
            }
        }
        if line.starts_with("    if: ") && line.contains("needs.changes.outputs.") {
            let value = line.strip_prefix("    if: ").expect("the if value");
            let stripped = if let Some(pos) = value.find(" && (") {
                value[pos + 5..]
                    .strip_suffix(')')
                    .expect("the existing condition is in brackets")
            } else {
                ""
            };
            if !stripped.is_empty() {
                out.push(format!("    if: {stripped}"));
            }
            i += 1;
            continue;
        }
        out.push(line.to_owned());
        i += 1;
    }
    out.join("\n") + "\n"
}

/// The `no-cache-files` pre-commit step of issue #209 in `hk.shared.pkl`, which the frozen pantheon-adr and library copies of `hk.pkl` do not
/// have: its comment and its `["no-cache-files"]` entry. A comparison with a pinned copy takes it out first;
/// `every_consumer_gets_the_workflow_the_script_and_the_hook_step_by_default` (tests/no_cache_files.rs) pins what it is. A text without it is
/// returned unchanged.
///
/// # Panics
///
/// Never panics; the regular expression is a fixed valid pattern.
pub fn without_no_cache_files_step(text: &str) -> String {
    Regex::new(r#"(?m)^(?:[ ]*//.*\n)*[ ]*\["no-cache-files"\] \{\n(?:.*\n)*?[ ]*\}\n"#)
        .expect("valid")
        .replace(text, "")
        .into_owned()
}

/// The `betterleaks` pre-commit step of issue #240 in `hk.shared.pkl`, which the frozen pantheon-adr and library copies of `hk.pkl` do not
/// have: its comment and its `["betterleaks"]` entry. A comparison with a pinned copy takes it out first;
/// `the_betterleaks_hook_step_*` (tests/secrets.rs) pins what it is. A text without it is returned unchanged.
///
/// # Panics
///
/// Never panics; the regular expression is a fixed valid pattern.
pub fn without_betterleaks_step(text: &str) -> String {
    Regex::new(r#"(?m)^(?:[ ]*//.*\n)*[ ]*\["betterleaks"\] \{\n(?:.*\n)*?[ ]*\}\n"#)
        .expect("valid")
        .replace(text, "")
        .into_owned()
}

/// The `branch-skew` pre-push step of issue #344 in `hk.shared.pkl`, which the frozen pantheon-adr and library copies of `hk.pkl` do not have:
/// its comment and its `["branch-skew"]` entry. A comparison with a pinned copy takes it out first;
/// `every_consumer_gets_the_script_and_the_pre_push_step_by_default` (tests/branch_skew.rs) pins what it is. A text without it is returned
/// unchanged.
///
/// # Panics
///
/// Never panics; the regular expression is a fixed valid pattern.
pub fn without_branch_skew_step(text: &str) -> String {
    Regex::new(r#"(?m)^(?:[ ]*//.*\n)*[ ]*\["branch-skew"\] \{\n(?:.*\n)*?[ ]*\}\n"#)
        .expect("valid")
        .replace(text, "")
        .into_owned()
}

/// The `sync-labels` workflow gains `.github/labels.retired.txt` in its `on.push.paths` filter, so the pinned
/// pantheon-adr copy is compared without that entry (ADR-0028).
pub fn without_retired_labels_path(text: &str) -> String {
    text.lines()
        .filter(|line| {
            !line
                .trim_start()
                .starts_with("- .github/labels.retired.txt")
        })
        .map(|line| format!("{line}\n"))
        .collect()
}

/// The package version, from the one `version = "..."` line of `pkl/PklProject`.
///
/// # Panics
///
/// Panics when `pkl/PklProject` cannot be read or does not have exactly one version line.
pub fn pkl_project_version() -> String {
    let text = read("pkl/PklProject");
    let line = Regex::new(r#"(?m)^[ \t]*version[ \t]*=[ \t]*"([^"]+)""#).expect("valid");
    let hits: Vec<_> = line.captures_iter(&text).collect();
    assert_eq!(hits.len(), 1, "PklProject has one version line");
    hits[0][1].to_owned()
}

/// The contract of a fixture, evaluated once for the process: a test file reads it from a `static`.
///
/// # Panics
///
/// Panics when the fixture's config cannot be evaluated.
pub fn render(fixture_name: &str) -> Value {
    eval(&fixture(fixture_name)).unwrap_or_else(|e| panic!("{fixture_name}: {e}"))
}

/// `render` with both recipes laid out as `separate`, for a comparison with the separate workflows a repository holds.
///
/// # Panics
///
/// Panics when the fixture does not evaluate.
#[must_use]
pub fn render_separate(fixture_name: &str) -> Value {
    let dir = crate::repo::temp_dir();
    let config = dir.path().join("separate.pkl");
    let text = format!(
        "amends \"file://{}\"\noptions {{ workflowLayout {{ [\"analysis\"] = \"separate\"; [\"testing\"] = \"separate\" }} }}\n",
        fixture(fixture_name).display()
    );
    std::fs::write(&config, text).expect("writing the wrapper config");
    eval(&config).unwrap_or_else(|e| panic!("{fixture_name}: {e}"))
}

/// The text of a file of a contract. Panics when the file has no content (an external file).
///
/// # Panics
///
/// Panics when the contract has no file with `path`, or that file has no `content` string.
pub fn content<'a>(contract: &'a Value, path: &str) -> &'a str {
    file(contract, path)["content"]
        .as_str()
        .unwrap_or_else(|| panic!("{path} has no content"))
}

/// The mode of a file of a contract, as the contract writes it (`"0644"`).
///
/// # Panics
///
/// Panics when the contract has no file with `path`, or that file has no `mode` string.
pub fn mode<'a>(contract: &'a Value, path: &str) -> &'a str {
    file(contract, path)["mode"]
        .as_str()
        .unwrap_or_else(|| panic!("{path} has no mode"))
}

/// The git blob hash of a text, as git computes it.
///
/// # Panics
///
/// Panics when git cannot be spawned, its stdin is unavailable, writing to it fails, or it cannot be waited on.
pub fn git_blob_sha(text: &str) -> String {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("git")
        .args(["hash-object", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("git runs");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(text.as_bytes())
        .expect("write to git");
    let output = child.wait_with_output().expect("git finishes");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// A JSON file of the pinned upstream copies, such as `blobs.json`, read from `crates/scaffold-package-tests/upstream`.
///
/// # Panics
///
/// Panics when the file cannot be read or is not valid JSON.
pub fn upstream_json(name: &str) -> Value {
    serde_json::from_str(&read(&format!(
        "crates/scaffold-package-tests/upstream/{name}"
    )))
    .unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The repository-relative path of an asset the package ships, found by name under `pkl/Builtins/<builtin>/assets/`. Panics when there is
/// no copy, or more than one, and names what it found.
///
/// # Panics
///
/// Panics when `pkl/Builtins` cannot be read, or when the asset has zero or more than one copy.
pub fn asset_path(name: &str) -> String {
    let builtins = root().join("pkl/Builtins");
    let mut found: Vec<String> = std::fs::read_dir(&builtins)
        .expect("the builtins folder exists")
        .flatten()
        .filter(|e| e.path().join("assets").join(name).exists())
        .map(|e| {
            format!(
                "pkl/Builtins/{}/assets/{name}",
                e.file_name().to_string_lossy()
            )
        })
        .collect();
    found.sort();
    assert_eq!(
        found.len(),
        1,
        "asset {name}: expected one copy under pkl/Builtins/*/assets, found {}: {}",
        found.len(),
        found.join(", ")
    );
    found.remove(0)
}

/// The pins are exactly these actions, each a 40 character commit with a version tag. The values move with the pin update workflow, so
/// they are not asserted.
///
/// # Panics
///
/// Panics when `pins` is not a list, a pin lacks a string `action`, `sha` or `version`, or the actions or their shapes differ from what is expected.
pub fn expect_pins(pins: &Value, actions: &[&str]) {
    let list = pins.as_array().expect("pins is a list");
    let mut got: Vec<&str> = list.iter().map(|p| p["action"].as_str().unwrap()).collect();
    got.sort_unstable();
    let mut want = actions.to_vec();
    want.sort_unstable();
    assert_eq!(got, want);
    let sha = Regex::new(r"^[0-9a-f]{40}$").unwrap();
    let version = Regex::new(r"^v\d+(\.\d+){0,2}$").unwrap();
    for pin in list {
        let action = pin["action"].as_str().unwrap();
        assert!(sha.is_match(pin["sha"].as_str().unwrap()), "{action}");
        assert!(
            version.is_match(pin["version"].as_str().unwrap()),
            "{action}"
        );
    }
}

/// Runs `actionlint` over workflow files in a temporary repository and returns what it printed. Empty means clean.
///
/// # Panics
///
/// Panics when the temporary directory or a workflow file cannot be written, or when `actionlint` cannot be run.
pub fn actionlint(files: &[(&str, &str)]) -> String {
    let dir = crate::repo::temp_dir();
    for (path, text) in files {
        let target = dir.path().join(path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, text).unwrap();
    }
    let output = std::process::Command::new("actionlint")
        .args(files.iter().map(|(path, _)| path))
        .current_dir(dir.path())
        .output()
        .expect("actionlint runs");
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// The job ids of a workflow with their names, in the order the workflow has them.
///
/// # Panics
///
/// Panics when the workflow is not valid YAML or has no `jobs` object.
pub fn jobs(workflow: &str) -> Vec<(String, Option<String>)> {
    let doc = crate::parse_yaml(workflow).expect("the workflow parses");
    doc["jobs"]
        .as_object()
        .expect("a workflow has jobs")
        .iter()
        .map(|(id, job)| (id.clone(), job["name"].as_str().map(str::to_owned)))
        .collect()
}

/// The lines that differ between two texts, from `diff -U0`: the ones only in `a` and the ones only in `b`.
///
/// # Panics
///
/// Panics when the temporary directory or the files cannot be written, or when `diff` cannot be run.
pub fn line_diff(a: &str, b: &str) -> (Vec<String>, Vec<String>) {
    let dir = crate::repo::temp_dir();
    std::fs::write(dir.path().join("a"), a).unwrap();
    std::fs::write(dir.path().join("b"), b).unwrap();
    let output = std::process::Command::new("diff")
        .arg("-U0")
        .arg(dir.path().join("a"))
        .arg(dir.path().join("b"))
        .output()
        .expect("diff runs");
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let pick = |sign: &str, header: &str| -> Vec<String> {
        text.lines()
            .filter(|l| l.starts_with(sign) && !l.starts_with(header))
            .map(|l| l[1..].to_owned())
            .collect()
    };
    (pick("-", "---"), pick("+", "+++"))
}
