//! Workflows of the repository's own that run a tool a Builtin also runs (#577, ADR-0049). The contract lists each Builtin's tools
//! (`builtinTools`), with how to switch the Builtin on when this repository has it off (ADR-0101). A workflow under
//! `.github/workflows/` that the contract does not render is read: the actions of its `uses:` values, the text of its `run:` steps, and
//! one step further, the text of each mise task (`mise run <task>`) and package script (`npm run <script>`, `bun run`, `pnpm run`,
//! `yarn run`) a step calls. A Builtin's tool found there is a duplicate. `migrate` and `check` report it, name the jobs that run it
//! and say which of the two to keep; `options.duplicateIgnore` names the files to leave alone. Nothing is changed.

use crate::paths::WORKFLOWS_DIR;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::contract::{BuiltinTools, Contract};
use crate::equality::parse_yaml;

/// The folder of the workflows a repository runs.
const WORKFLOWS: &str = WORKFLOWS_DIR;
/// The files a mise task can be declared in, and the folders of file tasks.
const MISE_FILES: [&str; 2] = ["mise.toml", ".mise.toml"];
const MISE_TASK_DIRS: [&str; 2] = [".mise/tasks", "mise-tasks"];

/// A workflow of the repository's own and the Builtins whose tools it runs: `overlaps` with the rendered ones, `offers` of the others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Duplicate {
    pub path: String,
    pub overlaps: Vec<Overlap>,
    pub offers: Vec<Offer>,
    /// The ids of the jobs that run a tool of a rendered Builtin, in the workflow's order.
    pub jobs: Vec<String>,
    /// Every job id of the workflow, in its order.
    pub all_jobs: Vec<String>,
}

/// A Builtin the repository has switched off and a workflow of its own runs the tool of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub builtin: String,
    pub tool: String,
    /// The ids of the jobs that run the Builtin's tools, in the workflow's order.
    pub jobs: Vec<String>,
    /// How to switch the Builtin on, as the package words it.
    pub switch_on: String,
    /// Whether the Builtin runs the tool in the git hooks only, so the job stays.
    pub hooks_only: bool,
    pub preferred: Option<Preferred>,
}

/// The Builtin the package prefers for the job another one also does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferred {
    pub builtin: String,
    /// How to switch it on; `None` when it is on already.
    pub switch_on: Option<String>,
}

/// One Builtin a workflow duplicates, the tool it was recognised by, and the files the Builtin renders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overlap {
    pub builtin: String,
    pub tool: String,
    pub rendered: Vec<String>,
    /// The ids of the jobs that run the Builtin's tools, in the workflow's order.
    pub jobs: Vec<String>,
    /// The workflow recipe that merges the Builtin, when one does.
    pub recipe: Option<String>,
}

/// The workflows of the repository's own under `root` that run a tool of a Builtin, in path order, leaving out the
/// files `duplicateIgnore` names (`*` leaves out every one).
#[must_use]
pub fn find(contract: &Contract, root: &Path) -> Vec<Duplicate> {
    let Some(tools) = &contract.builtin_tools else {
        return Vec::new();
    };
    let ignored: BTreeSet<&str> = contract
        .duplicate_ignore
        .iter()
        .flatten()
        .map(String::as_str)
        .collect();
    if ignored.contains("*") {
        return Vec::new();
    }
    let rendered: BTreeSet<&str> = contract.files.iter().map(|f| f.path.as_str()).collect();
    read_own_workflows(root)
        .into_iter()
        .filter(|own| !rendered.contains(own.path.as_str()) && !ignored.contains(own.path.as_str()))
        .filter_map(|OwnWorkflow { path, jobs }| {
            let overlaps: Vec<Overlap> = tools
                .iter()
                .filter_map(|tool| overlap(tool, &jobs, contract))
                .collect();
            let offers: Vec<Offer> = tools
                .iter()
                .filter_map(|tool| offer(tool, &jobs, tools))
                .collect();
            let all_jobs: Vec<String> = jobs.into_iter().map(|(id, _)| id).collect();
            let duplicating = all_jobs
                .iter()
                .filter(|id| overlaps.iter().any(|o| o.jobs.contains(id)))
                .cloned()
                .collect();
            (!overlaps.is_empty() || !offers.is_empty()).then_some(Duplicate {
                path,
                overlaps,
                offers,
                jobs: duplicating,
                all_jobs,
            })
        })
        .collect()
}

/// One warning per workflow, naming the Builtins and the ways to resolve it.
#[must_use]
pub fn warnings(contract: &Contract, root: &Path) -> Vec<String> {
    find(contract, root)
        .iter()
        .map(|found| warning(found, contract))
        .collect()
}

/// The error `check --strict` stops on when `found` holds a duplicate warning; `None` otherwise.
#[must_use]
pub fn strict_error(strict: bool, found: &[String]) -> Option<String> {
    (strict && !found.is_empty()).then(|| {
        format!(
            "error: --strict: {} workflow(s) of the repository's own duplicate a Builtin, so `check` fails",
            found.len()
        )
    })
}

fn warning(found: &Duplicate, contract: &Contract) -> String {
    let path = &found.path;
    let rendered = (!found.overlaps.is_empty()).then(|| overlap_text(found, contract));
    let offered = found.offers.iter().map(|offer| offer_text(found, offer));
    let findings: Vec<String> = rendered.into_iter().chain(offered).collect();
    format!(
        "{} Or keep {path}: add \"{path}\" to duplicateIgnore in the options of the scaffold config (docs/migrate.md#a-workflow-that-duplicates-a-builtin)",
        findings.join(" ")
    )
}

fn overlap_text(found: &Duplicate, contract: &Contract) -> String {
    let path = &found.path;
    let mut tools: Vec<&str> = found.overlaps.iter().map(|o| o.tool.as_str()).collect();
    tools.dedup();
    let builtins: Vec<&str> = found.overlaps.iter().map(|o| o.builtin.as_str()).collect();
    let files: Vec<&str> = found
        .overlaps
        .iter()
        .flat_map(|o| o.rendered.iter().map(String::as_str))
        .collect();
    let (noun, verb) = if builtins.len() == 1 {
        ("Builtin", "runs")
    } else {
        ("Builtins", "run")
    };
    let jobs = job_phrase(&found.jobs);
    let resolve = resolve_text(found, &found.jobs);
    let domains = domain_hints(found, contract);
    format!(
        "{path} runs {} in {jobs}, which the {} {noun} also {verb} ({}). Keep the {noun}: {resolve}.{domains}",
        and_list(&tools),
        and_list(&builtins),
        files.join(", ")
    )
}

/// The choices for a tool whose Builtin is off: the Builtin the package prefers for the job first, when there is one, then the tool's own.
fn offer_text(found: &Duplicate, offer: &Offer) -> String {
    let Offer {
        builtin,
        tool,
        jobs,
        switch_on,
        hooks_only,
        preferred,
    } = offer;
    let runs = format!("{} runs {tool} in {}", found.path, job_phrase(jobs));
    let offered = format!(
        "{runs}, which the scaffold offers as the {builtin} Builtin, off in this repository"
    );
    match preferred {
        Some(Preferred {
            builtin: better,
            switch_on: how,
        }) => {
            let start = how
                .as_ref()
                .map_or_else(String::new, |how| format!("{how}, render, then "));
            format!(
                "{runs}, and the scaffold prefers {better} for that work. Move to {better}: {start}run it in {} instead, fix what it reports and remove the {builtin} configuration. Or keep {builtin} and have the scaffold pin it and run it in the git hooks: {switch_on} and render.",
                job_phrase(jobs)
            )
        }
        None if *hooks_only => format!(
            "{offered}: it pins the tool and runs it in the git hooks. Use the Builtin: {switch_on} and render, and keep the job, which runs it in CI."
        ),
        None => format!(
            "{offered}. Use the Builtin: {switch_on}, render, then {}.",
            resolve_text(found, jobs)
        ),
    }
}

/// How to take `jobs` out of the workflow, once a Builtin does their work: the whole file when it holds no other job.
fn resolve_text(found: &Duplicate, jobs: &[String]) -> String {
    let path = &found.path;
    if found.all_jobs.len() == jobs.len() {
        return format!("move what only {path} does into a Preset, then `git rm {path}`");
    }
    let does = if jobs.len() == 1 { "does" } else { "do" };
    let jobs = job_phrase(jobs);
    format!(
        "move anything else {jobs} {does} into a Preset, then remove {jobs} from {path}, with any `needs` on it, and keep the other jobs"
    )
}

/// One sentence per domain the duplicating jobs belong to, with the workflow to add them to and the Preset call that does it.
/// Empty when none of the Builtins is in a recipe.
fn domain_hints(found: &Duplicate, contract: &Contract) -> String {
    let recipes: BTreeSet<&str> = found
        .overlaps
        .iter()
        .filter_map(|o| o.recipe.as_deref())
        .collect();
    recipes
        .into_iter()
        .map(|recipe| {
            let jobs: Vec<String> = found
                .jobs
                .iter()
                .filter(|id| {
                    found
                        .overlaps
                        .iter()
                        .any(|o| o.recipe.as_deref() == Some(recipe) && o.jobs.contains(id))
                })
                .cloned()
                .collect();
            domain_hint(recipe, &jobs, contract)
        })
        .collect()
}

fn domain_hint(recipe: &str, jobs: &[String], contract: &Contract) -> String {
    let file = crate::moved::recipe_file(recipe);
    let path = format!("{WORKFLOWS}/{file}");
    let layout = if contract.files.iter().any(|f| f.path == path) {
        ",".to_owned()
    } else {
        format!(" once `workflowLayout` no longer sets `{recipe}` to `separate`,")
    };
    let phrase = job_phrase(jobs);
    let (fits, it_needs) = if jobs.len() == 1 {
        ("fits", "it still needs")
    } else {
        ("fit", "they still need")
    };
    let mut chars = phrase.chars();
    let phrase: String = chars
        .next()
        .map(|c| c.to_ascii_uppercase())
        .into_iter()
        .chain(chars)
        .collect();
    format!(
        " {phrase} {fits} the {recipe} domain: add what {it_needs} there, in {file}{layout} with `Presets.amendWorkflow(workflows, \"{recipe}\", (w) -> w.addJob(\"<name>\", new Jobs.Job {{ ... }}))`."
    )
}

/// ``job `a` `` or ``jobs `a` and `b` ``.
fn job_phrase(jobs: &[String]) -> String {
    let noun = if jobs.len() == 1 { "job" } else { "jobs" };
    let quoted: Vec<String> = jobs.iter().map(|id| format!("`{id}`")).collect();
    let quoted: Vec<&str> = quoted.iter().map(String::as_str).collect();
    format!("{noun} {}", and_list(&quoted))
}

/// `a`, `a and b`, `a, b and c`.
fn and_list(items: &[&str]) -> String {
    match items.split_last() {
        None => String::new(),
        Some((last, [])) => (*last).to_owned(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// The workflow files directly under `.github/workflows/`, as paths from the root, in name order.
pub(crate) fn own_workflows(root: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(root.join(WORKFLOWS)) else {
        return Vec::new();
    };
    let mut out: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".yml") || name.ends_with(".yaml"))
        .map(|name| format!("{WORKFLOWS}/{name}"))
        .collect();
    out.sort();
    out
}

/// A workflow under `.github/workflows/` and what its jobs run.
pub(crate) struct OwnWorkflow {
    pub(crate) path: String,
    jobs: Vec<(String, Reads)>,
}

impl OwnWorkflow {
    /// Whether a job runs one of `commands` or uses one of `actions`.
    pub(crate) fn runs(&self, commands: &[&str], actions: &[&str]) -> bool {
        self.jobs
            .iter()
            .any(|(_, reads)| reads.runs(commands, actions))
    }
}

/// Every workflow under `root` that parses, in path order.
pub(crate) fn read_own_workflows(root: &Path) -> Vec<OwnWorkflow> {
    own_workflows(root)
        .into_iter()
        .filter_map(|path| {
            let text = std::fs::read_to_string(root.join(&path)).ok()?;
            let jobs = job_reads(&parse_yaml(&text).ok()?, root);
            Some(OwnWorkflow { path, jobs })
        })
        .collect()
}

/// What a workflow runs: the `uses:` values, and the `run:` text with the tasks and scripts it calls added.
struct Reads {
    actions: Vec<String>,
    text: String,
}

/// Each job of a workflow, by id, with what it runs.
fn job_reads(workflow: &Value, root: &Path) -> Vec<(String, Reads)> {
    let Some(jobs) = workflow.get("jobs").and_then(Value::as_object) else {
        return Vec::new();
    };
    jobs.iter()
        .map(|(id, job)| (id.clone(), Reads::of(job, root)))
        .collect()
}

impl Reads {
    fn of(job: &Value, root: &Path) -> Self {
        let mut reads = Self {
            actions: Vec::new(),
            text: String::new(),
        };
        reads.walk(job);
        let called = called_text(&reads.text, root);
        reads.text.push('\n');
        reads.text.push_str(&called);
        reads.text = without_comments(&reads.text);
        reads
    }

    /// Whether one of `commands` or `actions` is among what is read.
    fn runs<S: AsRef<str>>(&self, commands: &[S], actions: &[S]) -> bool {
        actions.iter().any(|action| {
            self.actions
                .iter()
                .any(|uses| uses_action(uses, action.as_ref()))
        }) || commands
            .iter()
            .any(|command| runs_command(&self.text, command.as_ref()))
    }

    fn walk(&mut self, node: &Value) {
        match node {
            Value::Object(map) => {
                for (key, value) in map {
                    match (key.as_str(), value) {
                        ("uses", Value::String(uses)) => self.actions.push(uses.clone()),
                        ("run", Value::String(run)) => {
                            self.text.push_str(run);
                            self.text.push('\n');
                        }
                        _ => self.walk(value),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|item| self.walk(item)),
            _ => {}
        }
    }
}

/// `text` without its comment lines: `# shellcheck disable=SC2086` runs nothing.
fn without_comments(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The text of every mise task and package script `text` calls, one step deep.
fn called_text(text: &str, root: &Path) -> String {
    static MISE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\bmise\s+(?:run|r)\s+([A-Za-z0-9:_./-]+)").expect("valid"));
    static SCRIPT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:npm|bun|pnpm|yarn)\s+run\s+([A-Za-z0-9:_./-]+)").expect("valid")
    });
    let tasks = MISE
        .captures_iter(text)
        .filter_map(|c| mise_task(root, &c[1]));
    let scripts = SCRIPT
        .captures_iter(text)
        .filter_map(|c| package_script(root, &c[1]));
    tasks.chain(scripts).collect::<Vec<_>>().join("\n")
}

/// A mise task's text: its `[tasks.<name>]` section in `mise.toml` or `.mise.toml`, its line in a `[tasks]` table, or its file
/// under `.mise/tasks/` or `mise-tasks/` (a `:` in the name is a folder).
fn mise_task(root: &Path, name: &str) -> Option<String> {
    MISE_FILES
        .iter()
        .filter_map(|file| std::fs::read_to_string(root.join(file)).ok())
        .find_map(|text| toml_task(&text, name))
        .or_else(|| {
            let relative = name.replace(':', "/");
            MISE_TASK_DIRS
                .iter()
                .find_map(|dir| std::fs::read_to_string(root.join(dir).join(&relative)).ok())
        })
}

/// The task `name` in mise TOML text, read by lines: a section of its own is its body up to the next header, and an entry of a
/// `[tasks]` table is its line.
fn toml_task(text: &str, name: &str) -> Option<String> {
    static HEADER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\s*\[([^\[\]]+)\]\s*(?:#.*)?$").expect("valid"));
    let quoted = format!("\"{name}\"");
    let own = [format!("tasks.{name}"), format!("tasks.{quoted}")];
    let mut section = String::new();
    let mut body: Option<String> = None;
    for line in text.lines() {
        if let Some(header) = HEADER.captures(line) {
            if body.is_some() {
                break;
            }
            section = header[1].trim().to_owned();
            if own.contains(&section) {
                body = Some(String::new());
            }
            continue;
        }
        match &mut body {
            Some(collected) => {
                collected.push_str(line);
                collected.push('\n');
            }
            None if section == "tasks" && entry_of(line, name, &quoted) => {
                return Some(line.to_owned());
            }
            None => {}
        }
    }
    body
}

fn entry_of(line: &str, name: &str, quoted: &str) -> bool {
    let key = line.trim_start();
    [name, quoted].iter().any(|k| {
        key.strip_prefix(k)
            .is_some_and(|rest| rest.trim_start().starts_with('='))
    })
}

/// The command of a script in `package.json`.
fn package_script(root: &Path, name: &str) -> Option<String> {
    let text = std::fs::read_to_string(root.join("package.json")).ok()?;
    let package: Value = serde_json::from_str(&text).ok()?;
    package
        .get("scripts")?
        .get(name)?
        .as_str()
        .map(str::to_owned)
}

/// The tool of `tools` a workflow's jobs run, with the files the Builtin renders and the jobs that run it; `None` when no job
/// runs any, the Builtin renders no file, or it has no CI job for the workflow's to repeat.
fn overlap(tools: &BuiltinTools, jobs: &[(String, Reads)], contract: &Contract) -> Option<Overlap> {
    if tools.hooks_only {
        return None;
    }
    let rendered: Vec<String> = contract
        .files
        .iter()
        .filter(|f| f.builtins.contains(&tools.name))
        .map(|f| f.path.clone())
        .collect();
    if rendered.is_empty() {
        return None;
    }
    let (tool, jobs) = matched(tools, jobs)?;
    Some(Overlap {
        builtin: tools.name.clone(),
        tool,
        recipe: tools.recipe.clone(),
        rendered,
        jobs,
    })
}

/// The same for a Builtin that is off: how to switch it on and what the package prefers. `None` when no job runs its tool, or the
/// contract says of no way to switch it on, as for a rendered one.
fn offer(tools: &BuiltinTools, jobs: &[(String, Reads)], all: &[BuiltinTools]) -> Option<Offer> {
    let switch_on = tools.switch_on.clone()?;
    let (tool, jobs) = matched(tools, jobs)?;
    let preferred = tools
        .preferred
        .as_ref()
        .and_then(|name| all.iter().find(|t| &t.name == name))
        .map(|better| Preferred {
            builtin: better.name.clone(),
            switch_on: better.switch_on.clone(),
        });
    Some(Offer {
        builtin: tools.name.clone(),
        tool,
        jobs,
        switch_on,
        hooks_only: tools.hooks_only,
        preferred,
    })
}

/// The first spelling of the Builtin's tool that a job runs, an action before a command, and the ids of every job that runs any.
fn matched(tools: &BuiltinTools, jobs: &[(String, Reads)]) -> Option<(String, Vec<String>)> {
    let uses = |reads: &Reads, action: &str| reads.actions.iter().any(|u| uses_action(u, action));
    let tool = tools
        .actions
        .iter()
        .find(|action| jobs.iter().any(|(_, reads)| uses(reads, action)))
        .or_else(|| {
            tools
                .commands
                .iter()
                .find(|command| jobs.iter().any(|(_, r)| runs_command(&r.text, command)))
        })?;
    let running = jobs
        .iter()
        .filter(|(_, reads)| reads.runs(&tools.commands, &tools.actions))
        .map(|(id, _)| id.clone())
        .collect();
    Some((tool.clone(), running))
}

/// Whether a `uses:` value is the action, at any ref, or a path inside it.
fn uses_action(uses: &str, action: &str) -> bool {
    let uses = uses.trim().to_ascii_lowercase();
    let action = action.to_ascii_lowercase();
    uses.strip_prefix(&action)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('@') || rest.starts_with('/'))
}

/// Whether `text` runs `command` as a whole word (or words), with an optional `@version`: `npx aislop@1 ci` runs `aislop`, and
/// `.aislop/config.yaml` or `aislop-report.md` do not.
fn runs_command(text: &str, command: &str) -> bool {
    let words: Vec<String> = command.split_whitespace().map(regex::escape).collect();
    let pattern = format!(
        r#"(?:^|[\s;&|(`'"/])(?:{})(?:@[\w.^~-]+)?(?:$|[\s;&|)`'"])"#,
        words.join(r"\s+")
    );
    Regex::new(&pattern).is_ok_and(|re| re.is_match(text))
}

#[cfg(test)]
mod tests {
    use crate::workflow_path;

    use super::*;
    use crate::contract::parse_contract;
    use crate::testutil::put;
    use serde_json::{Value, json};

    const HYGIENE: &str = workflow_path!("ai-hygiene.yml");

    fn contract(extra: Value) -> Contract {
        let mut j = json!({
            "schemaVersion": 4,
            "files": [
                {"path": workflow_path!("scan-aislop.yml"), "class": "owned", "mode": "0644", "content": "x", "builtins": ["aislop"]},
                {"path": workflow_path!("ci-agent-docs.yml"), "class": "owned", "mode": "0644", "content": "x", "builtins": ["ctxharness"]},
                {"path": workflow_path!("scan-zizmor.yml"), "class": "owned", "mode": "0644", "content": "x", "builtins": ["zizmor"]}
            ],
            "pins": [],
            "escapeHatch": {"uses": 0, "constructs": 0},
            "builtinTools": [
                {"name": "aislop", "commands": ["aislop"], "recipe": "analysis"},
                {"name": "ctxharness", "commands": ["ctxharness"]},
                {"name": "zizmor", "commands": ["zizmor"], "actions": ["zizmorcore/zizmor-action"], "recipe": "analysis"},
                {"name": "cargo-deny", "commands": ["cargo deny", "cargo-deny"]}
            ]
        });
        if let (Some(target), Some(more)) = (j.as_object_mut(), extra.as_object()) {
            target.extend(more.clone());
        }
        parse_contract(&j).expect("a valid contract")
    }

    fn summary(found: &[Duplicate]) -> Vec<(String, Vec<(String, String)>)> {
        found
            .iter()
            .map(|d| {
                (
                    d.path.clone(),
                    d.overlaps
                        .iter()
                        .map(|o| (o.builtin.clone(), o.tool.clone()))
                        .collect(),
                )
            })
            .collect()
    }

    fn personalities(root: &Path) {
        put(
            root,
            HYGIENE,
            "jobs:\n  hygiene:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - run: mise run ctx\n      - run: mise run slop:check && echo done\n",
        );
        put(
            root,
            "mise.toml",
            "[tools]\nnode = \"24\"\n\n[tasks.ctx]\nrun = \"ctxharness run --report\"\n\n[tasks.\"slop:check\"]\nrun = [\"bunx aislop@latest ci\", \"echo ok\"]\n",
        );
    }

    #[test]
    fn a_workflow_that_runs_the_builtins_tools_through_mise_tasks_is_a_duplicate_of_both() {
        let dir = tempfile::tempdir().unwrap();
        personalities(dir.path());
        let found = find(&contract(json!({})), dir.path());
        assert_eq!(
            summary(&found),
            vec![(
                HYGIENE.to_owned(),
                vec![
                    ("aislop".to_owned(), "aislop".to_owned()),
                    ("ctxharness".to_owned(), "ctxharness".to_owned())
                ]
            )]
        );
        assert_eq!(
            found[0].overlaps[0].rendered,
            vec![workflow_path!("scan-aislop.yml")]
        );
    }

    #[test]
    fn a_task_in_a_tasks_table_counts_and_the_same_key_in_another_table_does_not() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            HYGIENE,
            "jobs:\n  a:\n    steps:\n      - run: mise run lint\n      - run: mise run slop\n",
        );
        put(
            dir.path(),
            "mise.toml",
            "[env]\nslop = \"aislop\"\n\n[tasks]\nlinted = \"ctxharness run\"\nlint = \"zizmor .\"\n",
        );
        assert_eq!(
            summary(&find(&contract(json!({})), dir.path())),
            vec![(
                HYGIENE.to_owned(),
                vec![("zizmor".to_owned(), "zizmor".to_owned())]
            )],
            "lint is a task; slop is only an env key, and linted is another task"
        );
        put(
            dir.path(),
            "mise.toml",
            "[tasks]\n\"lint\" = { run = \"aislop ci\" }\n",
        );
        assert_eq!(
            summary(&find(&contract(json!({})), dir.path())),
            vec![(
                HYGIENE.to_owned(),
                vec![("aislop".to_owned(), "aislop".to_owned())]
            )],
            "a quoted key"
        );
    }

    #[test]
    fn an_action_a_package_script_and_a_two_word_command_are_recognised() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            workflow_path!("sec.yml"),
            "jobs:\n  a:\n    steps:\n      - uses: zizmorcore/zizmor-action@abc123\n",
        );
        put(
            dir.path(),
            workflow_path!("lint.yml"),
            "jobs:\n  a:\n    steps:\n      - run: npm run hygiene\n",
        );
        put(
            dir.path(),
            "package.json",
            "{\"scripts\": {\"hygiene\": \"npx aislop ci\"}}\n",
        );
        put(
            dir.path(),
            ".github/workflows/deny.yaml",
            "jobs:\n  a:\n    steps:\n      - run: cargo   deny check\n",
        );
        let found = find(&contract(json!({})), dir.path());
        assert_eq!(
            summary(&found),
            vec![
                (
                    workflow_path!("lint.yml").to_owned(),
                    vec![("aislop".to_owned(), "aislop".to_owned())]
                ),
                (
                    workflow_path!("sec.yml").to_owned(),
                    vec![("zizmor".to_owned(), "zizmorcore/zizmor-action".to_owned())]
                ),
            ],
            "cargo-deny renders no file, so it is not a duplicate"
        );
    }

    #[test]
    fn a_rendered_workflow_a_path_that_only_contains_a_tool_name_and_an_unread_task_are_not_duplicates()
     {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            workflow_path!("scan-aislop.yml"),
            "jobs: {a: {steps: [{run: aislop ci}]}}\n",
        );
        put(
            dir.path(),
            workflow_path!("own.yml"),
            "jobs:\n  a:\n    steps:\n      - run: cat .aislop/config.yaml .github/workflows/scan-aislop.yml aislop-report.md\n      - run: mise run missing\n      - run: echo zizmor-free\n",
        );
        put(dir.path(), workflow_path!("broken.yml"), "jobs: [\n");
        assert!(find(&contract(json!({})), dir.path()).is_empty());
    }

    #[test]
    fn a_comment_that_names_a_tool_runs_nothing() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            workflow_path!("own.yml"),
            "jobs:\n  a:\n    steps:\n      - run: |\n          # aislop ci runs elsewhere\n            # zizmor too\n          echo hi\n",
        );
        assert!(find(&contract(json!({})), dir.path()).is_empty());
    }

    #[test]
    fn an_ignored_file_or_every_file_with_a_star_is_left_out() {
        let dir = tempfile::tempdir().unwrap();
        personalities(dir.path());
        assert!(find(&contract(json!({"duplicateIgnore": [HYGIENE]})), dir.path()).is_empty());
        assert!(find(&contract(json!({"duplicateIgnore": ["*"]})), dir.path()).is_empty());
        assert_eq!(
            find(
                &contract(json!({"duplicateIgnore": [workflow_path!("other.yml")]})),
                dir.path()
            )
            .len(),
            1
        );
    }

    #[test]
    fn a_contract_without_builtin_tools_finds_nothing() {
        let dir = tempfile::tempdir().unwrap();
        personalities(dir.path());
        let mut c = contract(json!({}));
        c.builtin_tools = None;
        assert!(find(&c, dir.path()).is_empty());
    }

    #[test]
    fn check_fails_on_a_duplicate_only_under_strict() {
        let found = vec!["x".to_owned()];
        assert_eq!(
            strict_error(true, &found).as_deref(),
            Some(
                "error: --strict: 1 workflow(s) of the repository's own duplicate a Builtin, so `check` fails"
            )
        );
        assert_eq!(strict_error(false, &found), None);
        assert_eq!(strict_error(true, &[]), None);
    }

    #[test]
    fn the_warning_names_the_builtins_what_to_keep_and_the_ignore_option() {
        let dir = tempfile::tempdir().unwrap();
        personalities(dir.path());
        let found = warnings(&contract(json!({})), dir.path());
        assert_eq!(found.len(), 1, "{found:?}");
        for part in [
            ".github/workflows/ai-hygiene.yml runs aislop and ctxharness in job `hygiene`, which the aislop and ctxharness Builtins also run (.github/workflows/scan-aislop.yml, .github/workflows/ci-agent-docs.yml)",
            "Keep the Builtins: move what only .github/workflows/ai-hygiene.yml does into a Preset, then `git rm .github/workflows/ai-hygiene.yml`",
            "add \".github/workflows/ai-hygiene.yml\" to duplicateIgnore in the options of the scaffold config",
            "docs/migrate.md#a-workflow-that-duplicates-a-builtin",
        ] {
            assert!(found[0].contains(part), "{part}\n{}", found[0]);
        }
    }

    #[test]
    fn a_duplicating_job_among_others_is_named_and_the_file_is_not_removed() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            workflow_path!("ci.yml"),
            "jobs:\n  test:\n    steps:\n      - run: cargo test\n  deny:\n    steps:\n      - uses: actions/checkout@v4\n      - uses: zizmorcore/zizmor-action@abc123\n  docs:\n    steps:\n      - run: echo docs\n",
        );
        let c = contract(json!({}));
        let found = find(&c, dir.path());
        assert_eq!(found[0].overlaps[0].jobs, vec!["deny"]);
        assert_eq!(found[0].all_jobs, vec!["test", "deny", "docs"]);
        let line = warnings(&c, dir.path()).remove(0);
        for part in [
            "ci.yml runs zizmorcore/zizmor-action in job `deny`, which the zizmor Builtin also runs",
            "move anything else job `deny` does into a Preset, then remove job `deny` from .github/workflows/ci.yml, with any `needs` on it, and keep the other jobs",
        ] {
            assert!(line.contains(part), "{part}\n{line}");
        }
        assert!(!line.contains("git rm"), "{line}");
    }

    #[test]
    fn every_job_that_runs_a_tool_is_named_once_and_a_file_of_only_such_jobs_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            workflow_path!("scan.yml"),
            "jobs:\n  one:\n    steps:\n      - uses: zizmorcore/zizmor-action@abc123\n  two:\n    steps:\n      - run: zizmor . && aislop ci\n",
        );
        let c = contract(json!({}));
        let found = find(&c, dir.path());
        assert_eq!(found[0].all_jobs, found[0].jobs);
        let line = warnings(&c, dir.path()).remove(0);
        for part in [
            "in jobs `one` and `two`, which the aislop and zizmor Builtins also run",
            "then `git rm .github/workflows/scan.yml`",
        ] {
            assert!(line.contains(part), "{part}\n{line}");
        }
    }

    #[test]
    fn a_duplicate_of_a_recipe_builtin_names_the_domain_workflow_and_the_preset_call() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            workflow_path!("ci.yml"),
            "jobs:\n  test:\n    steps:\n      - run: cargo test\n  scan:\n    steps:\n      - run: zizmor .\n  docs:\n    steps:\n      - run: ctxharness run\n",
        );
        let line = warnings(&contract(json!({})), dir.path()).remove(0);
        let hint = "Job `scan` fits the analysis domain: add what it still needs there, in scan-analysis.yml once `workflowLayout` no longer sets `analysis` to `separate`, with `Presets.amendWorkflow(workflows, \"analysis\", (w) -> w.addJob(\"<name>\", new Jobs.Job { ... }))`";
        assert!(line.contains(hint), "{line}");
    }

    #[test]
    fn a_rendered_domain_workflow_needs_no_layout_setting() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            workflow_path!("scan.yml"),
            "jobs:\n  one:\n    steps:\n      - run: zizmor .\n  two:\n    steps:\n      - run: aislop ci\n",
        );
        let c = contract(json!({"files": [
            {"path": workflow_path!("scan-analysis.yml"), "class": "owned", "mode": "0644", "content": "x", "builtins": ["aislop", "zizmor"]}
        ]}));
        let line = warnings(&c, dir.path()).remove(0);
        let hint = "Jobs `one` and `two` fit the analysis domain: add what they still need there, in scan-analysis.yml, with `Presets.amendWorkflow(";
        assert!(line.contains(hint), "{line}");
        assert_eq!(line.matches("domain").count(), 1, "{line}");
    }

    fn with_offers() -> Contract {
        contract(json!({"builtinTools": [
            {"name": "aislop", "commands": ["aislop"]},
            {"name": "codeql", "actions": ["github/codeql-action/init"], "switchOn": "set `codeql = true` in options"},
            {"name": "markdownlint", "commands": ["markdownlint-cli2"], "switchOn": "set `markdownlint = true` in options", "hooksOnly": true, "preferred": "rumdl"},
            {"name": "rumdl", "commands": ["rumdl"], "hooksOnly": true},
            {"name": "biome", "commands": ["biome"], "hooksOnly": true, "switchOn": "set `biome = true` in options"}
        ]}))
    }

    #[test]
    fn the_tool_of_a_builtin_that_is_off_is_reported_with_the_way_to_switch_it_on() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            workflow_path!("sec.yml"),
            "jobs:\n  scan:\n    steps:\n      - uses: github/codeql-action/init@abc123\n",
        );
        let c = with_offers();
        let found = find(&c, dir.path());
        assert!(found[0].overlaps.is_empty());
        assert_eq!(found[0].offers.len(), 1);
        assert_eq!(
            warnings(&c, dir.path()),
            vec![
                ".github/workflows/sec.yml runs github/codeql-action/init in job `scan`, which the scaffold offers as the codeql Builtin, off in this repository. Use the Builtin: set `codeql = true` in options, render, then move what only .github/workflows/sec.yml does into a Preset, then `git rm .github/workflows/sec.yml`. Or keep .github/workflows/sec.yml: add \".github/workflows/sec.yml\" to duplicateIgnore in the options of the scaffold config (docs/migrate.md#a-workflow-that-duplicates-a-builtin)"
            ]
        );
    }

    #[test]
    fn a_tool_the_package_has_a_preferred_one_for_offers_the_preferred_one_first() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            workflow_path!("docs.yml"),
            "jobs:\n  md:\n    steps:\n      - run: npx markdownlint-cli2 .\n  build:\n    steps:\n      - run: echo hi\n",
        );
        let mut c = with_offers();
        let line = warnings(&c, dir.path()).remove(0);
        let first = "docs.yml runs markdownlint-cli2 in job `md`, and the scaffold prefers rumdl for that work. Move to rumdl: run it in job `md` instead, fix what it reports and remove the markdownlint configuration.";
        let second = "Or keep markdownlint and have the scaffold pin it and run it in the git hooks: set `markdownlint = true` in options and render.";
        let at = |part: &str| line.find(part).unwrap_or_else(|| panic!("{part}\n{line}"));
        assert!(at(first) < at(second), "{line}");
        assert!(!line.contains("git rm"), "{line}");

        for tool in c.builtin_tools.iter_mut().flatten() {
            if tool.name == "rumdl" {
                tool.switch_on = Some("remove \"rumdl\" from options.without".to_owned());
            }
        }
        let line = warnings(&c, dir.path()).remove(0);
        let off = "Move to rumdl: remove \"rumdl\" from options.without, render, then run it in job `md` instead";
        assert!(line.contains(off), "{line}");
    }

    #[test]
    fn a_job_that_runs_a_tool_the_scaffold_only_runs_in_the_hooks_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            workflow_path!("lint.yml"),
            "jobs:\n  md:\n    steps:\n      - run: rumdl check .\n",
        );
        let mut c = with_offers();
        c.files[0].builtins.push("rumdl".to_owned());
        assert!(
            find(&c, dir.path()).is_empty(),
            "rumdl is on, and no job of the scaffold runs it"
        );
        put(
            dir.path(),
            workflow_path!("lint.yml"),
            "jobs:\n  js:\n    steps:\n      - run: npx biome ci\n",
        );
        let line = warnings(&c, dir.path()).remove(0);
        for part in [
            "which the scaffold offers as the biome Builtin, off in this repository: it pins the tool and runs it in the git hooks",
            "set `biome = true` in options and render, and keep the job",
        ] {
            assert!(line.contains(part), "{part}\n{line}");
        }
        assert!(!line.contains("git rm"), "{line}");
    }

    #[test]
    fn a_workflow_with_a_rendered_and_an_offered_tool_gets_one_warning_with_both() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            workflow_path!("all.yml"),
            "jobs:\n  slop:\n    steps:\n      - run: aislop ci\n  scan:\n    steps:\n      - uses: github/codeql-action/init@abc123\n",
        );
        let lines = warnings(&with_offers(), dir.path());
        assert_eq!(lines.len(), 1, "{lines:?}");
        for part in [
            "all.yml runs aislop in job `slop`, which the aislop Builtin also runs",
            "then remove job `slop` from",
            "all.yml runs github/codeql-action/init in job `scan`, which the scaffold offers",
            "then remove job `scan` from",
        ] {
            assert!(lines[0].contains(part), "{part}\n{}", lines[0]);
        }
        assert_eq!(lines[0].matches("Or keep").count(), 1, "{lines:?}");
    }

    #[test]
    fn a_duplicate_of_a_builtin_in_no_recipe_names_no_domain() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            workflow_path!("docs.yml"),
            "jobs:\n  docs:\n    steps:\n      - run: ctxharness run\n",
        );
        let line = warnings(&contract(json!({})), dir.path()).remove(0);
        assert!(!line.contains("domain"), "{line}");
    }
}
