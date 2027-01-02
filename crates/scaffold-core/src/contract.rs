//! The contract: the one JSON document the pkl package renders and the runner reads.

use crate::paths::WORKFLOWS_PREFIX;
use crate::pkl::PklError;
use crate::semver::NotAVersion;
use crate::versions::VersionCommentError;
use serde::{Deserialize, Serialize};

pub const SUPPORTED_SCHEMA_VERSION: u32 = 4;

/// The schema the pkl package is held to, compiled in so the runner needs no file next to it. It is generated from the types
/// below by `examples/render-contract-schema.rs`; `contract_drift` fails when the committed file is not what the generator
/// writes ([docs/contract-drift.md](../../../docs/contract-drift.md)).
pub(crate) const SCHEMA: &str = include_str!("../../../contract.schema.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum FileClass {
    Owned,
    Seed,
    External,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Mode {
    #[serde(rename = "0644")]
    Regular,
    #[serde(rename = "0755")]
    Executable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContractFile {
    pub path: String,
    pub class: FileClass,
    pub mode: Mode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Jinja source the runner renders with `context`. After `parse_contract` it is gone and `content` holds the result.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    /// The values the template reads. Only allowed with `template`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<serde_json::Map<String, serde_json::Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remove_on_detach: Option<bool>,
    /// The Builtins that render this file, by name. Empty for a file no Builtin owns (a Preset's file, one the repository adds).
    /// The runner records it in the manifest (#586).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub builtins: Vec<String>,
    /// The jobs of this workflow that a Preset replaced whole (`Workflow.replaceJob`), by key. `check` names them (#576).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replaced_jobs: Vec<String>,
    /// The jobs a Preset added to this workflow (`Workflow.addJob`), by key. `check` names them (#773).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added_jobs: Vec<String>,
    /// The built-in jobs a Preset removed from this workflow (`Workflow.removeJob`), by key. `check` names them (#774).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed_jobs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Pin {
    pub action: String,
    pub sha: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct EscapeHatch {
    pub uses: u64,
    pub constructs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Requires {
    pub runner: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SecurityBuiltin {
    pub name: String,
    pub enabled: bool,
}

/// The tools one Builtin's jobs run, so the runner can tell when a workflow of the repository's own runs the same tool (ADR-0049).
/// `commands` are command names as a step or task writes them (`aislop`, `cargo deny`); `actions` are action prefixes (`owner/repo`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltinTools {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<String>,
    /// The workflow recipe that merges this Builtin (`analysis`, `testing`), so the duplicate advice can name the domain workflow
    /// a job fits. Absent for a Builtin in no recipe.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipe: Option<String>,
    /// How to switch the Builtin on, for one this config does not render (ADR-0101). Absent for a rendered one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub switch_on: Option<String>,
    /// Whether the Builtin runs the tool in the git hooks and has no CI job, so a job that runs it repeats nothing. Absent when it has one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hooks_only: bool,
    /// The Builtin the package prefers for the same job, which the duplicate advice offers first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preferred: Option<String>,
}

/// A workflow, script or action of the repository's own, and why it is not the scaffold's (`options.localFiles`, ADR-0100).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LocalFile {
    /// The path from the repository root, or the folder of one action with its trailing slash.
    pub path: String,
    /// Why the file stays in the repository, or the link to the issue that proposes it to the scaffold.
    pub reason: String,
}

/// An option the config sets that is deprecated, and what to do instead (#757). The runner warns about each one; `--strict` does not yet
/// refuse it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Deprecation {
    /// The option, as the config names it: `backlogReadiness`, `issueReview.fieldId`.
    pub option: String,
    /// What to set or run instead, as a sentence.
    pub instead: String,
}

/// A file the package has moved (ADR-0074): a copy at `from` fails `check`, and `render` moves it to `to` with its content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FileMove {
    pub from: String,
    pub to: String,
    /// The package version that moved the file.
    pub since: String,
    /// Why, as a sentence without its full stop.
    pub reason: String,
    /// What the owner still has to edit by hand, when the move cannot rewrite it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manual: Option<String>,
}

/// A workflow the package has given a new `name:` (ADR-0084): a `workflow_run` listener of the repository's own that names `from`
/// would never run again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct WorkflowRename {
    pub from: String,
    pub to: String,
}

/// The GitHub security settings the repository asks for (#1000): `true` when it wants the setting on. `false` asks for nothing, so
/// the runner neither compares the setting nor turns it off.
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent settings of GitHub, each on or not asked for, as the contract writes them"
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SecuritySettings {
    pub private_vulnerability_reporting: bool,
    pub secret_scanning: bool,
    pub secret_scanning_push_protection: bool,
    pub dependabot_alerts: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Contract {
    pub schema_version: u32,
    pub files: Vec<ContractFile>,
    pub pins: Vec<Pin>,
    pub escape_hatch: EscapeHatch,
    /// Where the package was loaded from, so the runner can read its version. Absent for a local package.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package_uri: Option<String>,
    /// The oldest runner that can render this package.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires: Option<Requires>,
    /// Builtins owned by Security: the runner warns when one is disabled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub security_builtins: Option<Vec<SecurityBuiltin>>,
    /// The tools each Builtin runs, rendered or switched off, for the duplicate check of `migrate` and `check` (ADR-0049, ADR-0101). Absent
    /// when none is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub builtin_tools: Option<Vec<BuiltinTools>>,
    /// `options.duplicateIgnore`: workflows of the repository's own that the duplicate check leaves alone, by path, or `*` for all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duplicate_ignore: Option<Vec<String>>,
    /// `options.localFiles`: the workflows, scripts and actions of the repository's own, each with its reason (ADR-0100). Absent when the
    /// option is not set, and then `check` asks for no reason; an empty list asks for one for every such file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_files: Option<Vec<LocalFile>>,
    /// The Preset files the config applies, by path under `presets/` or `.scaffold/presets/`, relative to the config. Absent when
    /// it applies none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presets: Option<Vec<String>>,
    /// The deprecated options the config sets (#757). Absent when it sets none, so an older runner only sees it from a config that
    /// still uses one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deprecations: Option<Vec<Deprecation>>,
    /// The files the package has moved (ADR-0074). Absent when none applies to this repository.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moves: Option<Vec<FileMove>>,
    /// The names the package's workflows had before (ADR-0084). Absent when none applies to this repository.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub renamed_workflows: Option<Vec<WorkflowRename>>,
    /// `options.securitySettings`: what `pantheon-scaffold settings` compares with GitHub (#1000). Absent from a package older than
    /// the option.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub security_settings: Option<SecuritySettings>,
}

impl Contract {
    /// The key of the workflow at `.github/workflows/<file>`, when the package moved it there: a moved workflow keeps its key,
    /// which is the name of the file it moved from (ADR-0084). `None` for a file that did not move.
    #[must_use]
    pub fn moved_workflow_key(&self, file: &str) -> Option<&str> {
        let path = format!("{WORKFLOWS_PREFIX}{file}");
        let moved = self.moves.iter().flatten().find(|m| m.to == path)?;
        moved
            .from
            .strip_prefix(WORKFLOWS_PREFIX)?
            .strip_suffix(".yml")
    }
}

/// Why there is no contract to render from.
#[derive(Debug)]
#[non_exhaustive]
pub enum ContractError {
    /// The package speaks a newer `schemaVersion` than this runner.
    SchemaTooNew { found: f64 },
    /// A `schemaVersion` this runner does not read, or none.
    SchemaUnsupported { found: Option<serde_json::Value> },
    /// The document does not match the schema, one sentence for each problem.
    Schema { problems: Vec<String> },
    /// The document matches the schema but not the types.
    Shape(serde_json::Error),
    /// A file breaks a rule.
    File { path: String, problem: FileProblem },
    /// A file path or a Preset is listed twice.
    ListedTwice { path: String },
    /// A declared move breaks a rule.
    Move {
        from: String,
        to: String,
        problem: MoveProblem,
    },
    /// A pinned `uses:` line of a file cannot have its version comment.
    Comment {
        path: String,
        source: VersionCommentError,
    },
    /// A file's template does not render.
    Template {
        path: String,
        source: minijinja::Error,
    },
    /// pkl gave no document.
    Pkl(PklError),
}

/// The rule a contract file breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileProblem {
    ExternalWithContent,
    OwnedWithoutContent,
    SeedWithoutContent,
    ContentAndTemplate,
    ContextWithoutTemplate,
    RemoveOnDetachNotOwned,
}

/// The rule a declared move breaks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveProblem {
    PathOutside,
    NewNotWritten,
    OldStillRendered,
    PathInTwoMoves,
    Since(NotAVersion),
}

impl std::fmt::Display for FileProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::ExternalWithContent => "an external file must not carry content",
            Self::OwnedWithoutContent => "a owned file needs content",
            Self::SeedWithoutContent => "a seed file needs content",
            Self::ContentAndTemplate => "a file carries content or a template, not both",
            Self::ContextWithoutTemplate => "a context needs a template",
            Self::RemoveOnDetachNotOwned => "removeOnDetach is only allowed on owned files",
        })
    }
}

impl std::fmt::Display for MoveProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PathOutside => f.write_str("both paths are relative paths inside the repository"),
            Self::NewNotWritten => f.write_str("the new path is not a file the runner writes"),
            Self::OldStillRendered => f.write_str("the old path is still rendered"),
            Self::PathInTwoMoves => f.write_str("a path is in two moves"),
            Self::Since(cause) => cause.fmt(f),
        }
    }
}

impl std::fmt::Display for ContractError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        const NO_MATCH: &str = "contract does not match the schema:\n  ";
        match self {
            Self::SchemaTooNew { found } => write!(
                f,
                "contract schemaVersion {found} is newer than this runner supports ({SUPPORTED_SCHEMA_VERSION}): the package needs a newer runner"
            ),
            Self::SchemaUnsupported { found } => {
                let shown = found
                    .as_ref()
                    .map_or_else(|| "undefined".to_owned(), ToString::to_string);
                write!(
                    f,
                    "unsupported contract schemaVersion {shown}, this runner supports {SUPPORTED_SCHEMA_VERSION}"
                )
            }
            Self::Schema { problems } => write!(f, "{NO_MATCH}{}", problems.join("\n  ")),
            Self::Shape(cause) => write!(f, "{NO_MATCH}{cause}"),
            Self::File { path, problem } => write!(f, "{path}: {problem}"),
            Self::ListedTwice { path } => write!(f, "{path}: listed twice"),
            Self::Move { from, to, problem } => write!(f, "move {from} -> {to}: {problem}"),
            Self::Comment { path, source } => write!(f, "{path}: {source}"),
            Self::Template { path, source } => {
                write!(f, "{path}: template error: {source:#}")
            }
            Self::Pkl(cause) => cause.fmt(f),
        }
    }
}

impl std::error::Error for ContractError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Shape(cause) => Some(cause),
            Self::Comment { source, .. } => Some(source),
            Self::Template { source, .. } => Some(source),
            Self::Pkl(cause) => Some(cause),
            Self::Move {
                problem: MoveProblem::Since(cause),
                ..
            } => Some(cause),
            Self::SchemaTooNew { .. }
            | Self::SchemaUnsupported { .. }
            | Self::Schema { .. }
            | Self::File { .. }
            | Self::ListedTwice { .. }
            | Self::Move { .. } => None,
        }
    }
}

/// Checks the schema version first, so an unknown version gets a clear message, then the structure and the rules the
/// schema cannot say.
///
/// # Errors
/// Returns an error when the schema version is missing, unsupported or newer than this runner, the value does not match the schema, a file breaks a rule (an external file with content, a file without content, both content and a template, a context without a template, `removeOnDetach` on a non-owned file), a template fails to render, or a file path or preset is listed twice.
///
/// # Panics
/// Panics if the embedded `contract.schema.json` is not valid JSON, an internal invariant.
pub fn parse_contract(json: &serde_json::Value) -> Result<Contract, ContractError> {
    let version = json.get("schemaVersion");
    let supported = f64::from(SUPPORTED_SCHEMA_VERSION);
    match version.and_then(serde_json::Value::as_f64) {
        Some(v) if v > supported => {
            return Err(ContractError::SchemaTooNew { found: v });
        }
        Some(v) if v == supported => {}
        _ => {
            return Err(ContractError::SchemaUnsupported {
                found: version.cloned(),
            });
        }
    }
    let schema: serde_json::Value =
        serde_json::from_str(SCHEMA).expect("contract.schema.json is valid JSON");
    let problems = crate::schema::validate(json, &schema, "#");
    if !problems.is_empty() {
        return Err(ContractError::Schema { problems });
    }
    let mut contract: Contract =
        serde_json::from_value(json.clone()).map_err(ContractError::Shape)?;
    for f in &mut contract.files {
        let has_text = f.content.is_some() || f.template.is_some();
        let problem = if f.class == FileClass::External && has_text {
            Some(FileProblem::ExternalWithContent)
        } else if f.class != FileClass::External && !has_text {
            Some(if f.class == FileClass::Owned {
                FileProblem::OwnedWithoutContent
            } else {
                FileProblem::SeedWithoutContent
            })
        } else if f.content.is_some() && f.template.is_some() {
            Some(FileProblem::ContentAndTemplate)
        } else if f.context.is_some() && f.template.is_none() {
            Some(FileProblem::ContextWithoutTemplate)
        } else if f.remove_on_detach == Some(true) && f.class != FileClass::Owned {
            Some(FileProblem::RemoveOnDetachNotOwned)
        } else {
            None
        };
        if let Some(problem) = problem {
            return Err(ContractError::File {
                path: f.path.clone(),
                problem,
            });
        }
    }
    for f in &mut contract.files {
        if let Some(source) = f.template.take() {
            let context = f.context.take().unwrap_or_default();
            f.content = Some(crate::template::render(&f.path, &source, &context)?);
        }
    }
    let mut seen = std::collections::HashSet::new();
    if let Some(dup) = contract
        .files
        .iter()
        .find(|f| !seen.insert(f.path.as_str()))
    {
        return Err(ContractError::ListedTwice {
            path: dup.path.clone(),
        });
    }
    crate::path_moves::validate(&contract)?;
    let mut seen = std::collections::HashSet::new();
    if let Some(dup) = contract
        .presets
        .iter()
        .flatten()
        .find(|p| !seen.insert(p.as_str()))
    {
        return Err(ContractError::ListedTwice { path: dup.clone() });
    }
    Ok(contract)
}

#[cfg(test)]
mod tests {
    use crate::workflow_path;

    use super::*;
    use serde_json::{Value, json};

    fn base() -> Value {
        json!({
            "schemaVersion": 4,
            "files": [
                { "path": workflow_path!("ci.yml"), "class": "owned", "mode": "0644", "content": "name: ci\n" },
                { "path": "scripts/run.sh", "class": "seed", "mode": "0755", "content": "#!/bin/sh\n" },
                { "path": ".github/CODEOWNERS", "class": "external", "mode": "0644" }
            ],
            "pins": [{ "action": "actions/checkout", "sha": "0123456789abcdef0123456789abcdef01234567", "version": "v4.2.2" }],
            "escapeHatch": { "uses": 0, "constructs": 0 }
        })
    }

    fn err(json: &Value) -> String {
        parse_contract(json).unwrap_err().to_string()
    }

    #[test]
    fn a_valid_contract_parses_and_keeps_every_file() {
        let c = parse_contract(&base()).unwrap();
        assert_eq!(c.files.len(), 3);
        assert_eq!(c.files[1].mode, Mode::Executable);
        assert_eq!(c.files[2].class, FileClass::External);
        assert_eq!(c.pins[0].version, "v4.2.2");
    }

    #[test]
    fn the_optional_fields_are_read() {
        let mut j = base();
        j["packageUri"] = json!("package://example.invalid/pantheon@0.2.0");
        j["requires"] = json!({ "runner": "0.2.0" });
        j["securityBuiltins"] = json!([{ "name": "codeql", "enabled": false }]);
        let c = parse_contract(&j).unwrap();
        assert_eq!(c.requires.unwrap().runner, "0.2.0");
        assert!(!c.security_builtins.unwrap()[0].enabled);
        assert!(c.package_uri.is_some());
    }

    #[test]
    fn the_tools_of_the_builtins_and_the_ignored_duplicates_are_read_and_an_empty_name_is_refused()
    {
        let mut j = base();
        j["builtinTools"] = json!([
            { "name": "aislop", "commands": ["aislop"] },
            { "name": "zizmor", "commands": ["zizmor"], "actions": ["zizmorcore/zizmor-action"] }
        ]);
        j["duplicateIgnore"] = json!([workflow_path!("ai-hygiene.yml")]);
        let c = parse_contract(&j).unwrap();
        let tools = c.builtin_tools.unwrap();
        assert_eq!(tools[0].name, "aislop");
        assert!(tools[0].actions.is_empty());
        assert_eq!(tools[1].actions, vec!["zizmorcore/zizmor-action"]);
        assert_eq!(
            c.duplicate_ignore.unwrap(),
            vec![workflow_path!("ai-hygiene.yml")]
        );
        let mut j = base();
        j["builtinTools"] = json!([{ "name": "", "commands": ["x"] }]);
        assert!(err(&j).contains("builtinTools"), "{}", err(&j));
    }

    #[test]
    fn a_lifecycle_field_with_the_wrong_shape_is_refused() {
        // The cases of "a lifecycle field with the wrong shape is rejected" in the TypeScript contract tests, deleted in Phase 7e (docs/ts-tooling-test-mapping.md).
        let cases: [(&str, Value, &str); 6] = [
            ("packageUri", json!(3), "packageUri"),
            ("requires", json!({}), "missing runner"),
            (
                "requires",
                json!({ "runner": "0.1.0", "pkl": "0.32.0" }),
                "unexpected pkl",
            ),
            (
                "securityBuiltins",
                json!([{ "name": "x" }]),
                "missing enabled",
            ),
            (
                "securityBuiltins",
                json!([{ "name": "x", "enabled": "yes" }]),
                "must be boolean",
            ),
            ("files/0/removeOnDetach", json!("yes"), "must be boolean"),
        ];
        for (field, value, expected) in cases {
            let mut j = base();
            match field.split_once('/') {
                Some(("files", rest)) => {
                    let (index, key) = rest.split_once('/').unwrap();
                    j["files"][index.parse::<usize>().unwrap()][key] = value;
                }
                _ => j[field] = value,
            }
            let message = err(&j);
            assert!(
                message.contains(expected),
                "{field}: expected {expected:?} in {message:?}"
            );
        }
    }

    #[test]
    fn a_contract_serialises_back_to_the_same_json() {
        let j = base();
        assert_eq!(
            serde_json::to_value(parse_contract(&j).unwrap()).unwrap(),
            j
        );
    }

    #[test]
    fn an_unknown_schema_version_is_refused_before_anything_else() {
        assert_eq!(
            err(&json!({ "schemaVersion": 5 })),
            "contract schemaVersion 5 is newer than this runner supports (4): the package needs a newer runner"
        );
        assert_eq!(
            err(&json!({})),
            "unsupported contract schemaVersion undefined, this runner supports 4"
        );
        assert_eq!(
            err(&Value::Null),
            "unsupported contract schemaVersion undefined, this runner supports 4"
        );
    }

    #[test]
    fn a_contract_that_does_not_match_the_schema_is_refused_with_every_problem_listed() {
        let mut j = base();
        j["files"][0]["class"] = json!("weird");
        j["files"][0]["mode"] = json!("0777");
        j["pins"][0]["sha"] = json!("abc");
        j["extra"] = json!(true);
        assert_eq!(
            err(&j),
            "contract does not match the schema:\n  \
             #/files/0/class: must be one of [\"owned\",\"seed\",\"external\"]\n  \
             #/files/0/mode: must be one of [\"0644\",\"0755\"]\n  \
             #/pins/0/sha: does not match ^[0-9a-f]{40}$\n  #: unexpected extra"
        );
    }

    #[test]
    fn the_schema_rejects_a_missing_required_key() {
        let mut j = base();
        j.as_object_mut().unwrap().remove("escapeHatch");
        assert_eq!(
            err(&j),
            "contract does not match the schema:\n  #: missing escapeHatch"
        );
    }

    #[test]
    fn an_external_file_must_not_carry_content() {
        let mut j = base();
        j["files"][2]["content"] = json!("x");
        assert_eq!(
            err(&j),
            ".github/CODEOWNERS: an external file must not carry content"
        );
    }

    #[test]
    fn an_owned_or_seed_file_needs_content() {
        let mut j = base();
        j["files"][0].as_object_mut().unwrap().remove("content");
        assert_eq!(
            err(&j),
            ".github/workflows/ci.yml: a owned file needs content"
        );
        let mut j = base();
        j["files"][1].as_object_mut().unwrap().remove("content");
        assert_eq!(err(&j), "scripts/run.sh: a seed file needs content");
    }

    #[test]
    fn remove_on_detach_is_only_allowed_on_owned_files() {
        let mut j = base();
        j["files"][1]["removeOnDetach"] = json!(true);
        assert_eq!(
            err(&j),
            "scripts/run.sh: removeOnDetach is only allowed on owned files"
        );
        let mut j = base();
        j["files"][1]["removeOnDetach"] = json!(false);
        assert!(parse_contract(&j).is_ok());
        let mut j = base();
        j["files"][0]["removeOnDetach"] = json!(true);
        assert!(parse_contract(&j).is_ok());
    }

    #[test]
    fn a_path_listed_twice_is_refused() {
        let mut j = base();
        j["files"][1]["path"] = json!(workflow_path!("ci.yml"));
        assert_eq!(err(&j), ".github/workflows/ci.yml: listed twice");
    }
    #[test]
    fn the_presets_a_config_applies_are_read_and_written_back() {
        let mut j = base();
        j["presets"] = json!([
            "presets/ci.pkl",
            "presets/extra/more.pkl",
            ".scaffold/presets/ci.pkl"
        ]);
        let c = parse_contract(&j).unwrap();
        assert_eq!(
            c.presets.as_deref(),
            Some(
                &[
                    "presets/ci.pkl".to_owned(),
                    "presets/extra/more.pkl".to_owned(),
                    ".scaffold/presets/ci.pkl".to_owned()
                ][..]
            )
        );
        assert_eq!(serde_json::to_value(c).unwrap(), j);
    }

    #[test]
    fn a_contract_without_presets_has_none_and_writes_none() {
        let c = parse_contract(&base()).unwrap();
        assert_eq!(c.presets, None);
        assert!(serde_json::to_value(c).unwrap().get("presets").is_none());
    }

    #[test]
    fn a_preset_must_be_a_pkl_file_under_presets_or_scaffold_presets() {
        for bad in [
            "ci.pkl",
            "presets/ci.yml",
            "presets/",
            "other/presets/ci.pkl",
            "presets/../ci.pkl",
            "/presets/ci.pkl",
            ".scaffold/ci.pkl",
            ".scaffold/presets/../ci.pkl",
            "x/.scaffold/presets/ci.pkl",
            ".scaffold/presets/",
        ] {
            let mut j = base();
            j["presets"] = json!([bad]);
            let message = err(&j);
            assert!(
                message.starts_with(
                    "contract does not match the schema:\n  #/presets/0: does not match"
                ),
                "{bad}: {message}"
            );
        }
    }

    #[test]
    fn a_preset_listed_twice_is_refused() {
        let mut j = base();
        j["presets"] = json!(["presets/ci.pkl", "presets/ci.pkl"]);
        assert_eq!(err(&j), "presets/ci.pkl: listed twice");
    }

    #[test]
    fn presets_must_be_a_list_of_strings() {
        let mut j = base();
        j["presets"] = json!("presets/ci.pkl");
        assert_eq!(
            err(&j),
            "contract does not match the schema:\n  #/presets: must be array, got string"
        );
        j["presets"] = json!([3]);
        assert_eq!(
            err(&j),
            "contract does not match the schema:\n  #/presets/0: must be string, got integer"
        );
    }

    fn templated(extra: Value) -> Value {
        let mut j = base();
        let mut file = json!({ "path": "rust-toolchain.toml", "class": "owned", "mode": "0644" });
        for (k, v) in extra.as_object().unwrap() {
            file[k] = v.clone();
        }
        j["files"].as_array_mut().unwrap().push(file);
        j
    }

    #[test]
    fn a_template_is_rendered_with_its_context_when_the_contract_is_parsed() {
        let j = templated(json!({
            "template": "channel = \"{{ toolchain }}\"\n",
            "context": { "toolchain": "1.96.1" }
        }));
        let c = parse_contract(&j).unwrap();
        let f = c.files.last().unwrap();
        assert_eq!(f.content.as_deref(), Some("channel = \"1.96.1\"\n"));
        assert_eq!((f.template.as_ref(), f.context.as_ref()), (None, None));
    }

    #[test]
    fn a_template_without_a_context_renders_with_none() {
        let c = parse_contract(&templated(json!({ "template": "plain\n" }))).unwrap();
        assert_eq!(c.files.last().unwrap().content.as_deref(), Some("plain\n"));
    }

    #[test]
    fn a_file_with_content_and_a_template_is_refused() {
        let j = templated(json!({ "content": "x\n", "template": "y\n" }));
        assert_eq!(
            err(&j),
            "rust-toolchain.toml: a file carries content or a template, not both"
        );
    }

    #[test]
    fn a_context_without_a_template_is_refused() {
        let j = templated(json!({ "content": "x\n", "context": { "a": "b" } }));
        assert_eq!(err(&j), "rust-toolchain.toml: a context needs a template");
    }

    #[test]
    fn an_external_file_must_not_carry_a_template() {
        let mut j = base();
        j["files"][2]["template"] = json!("x\n");
        assert_eq!(
            err(&j),
            ".github/CODEOWNERS: an external file must not carry content"
        );
    }

    #[test]
    fn a_template_that_cannot_render_refuses_the_whole_contract() {
        let j = templated(json!({ "template": "a = {{ missing }}\n", "context": {} }));
        let e = err(&j);
        assert!(
            e.starts_with("rust-toolchain.toml: template error: undefined value"),
            "{e}"
        );
    }

    #[test]
    fn a_contract_from_an_older_version_is_refused() {
        let mut j = base();
        j["schemaVersion"] = json!(1);
        assert_eq!(
            err(&j),
            "unsupported contract schemaVersion 1, this runner supports 4"
        );
    }

    #[test]
    fn an_error_keeps_the_cause_it_has_as_its_source() {
        use std::error::Error as _;
        let shape =
            ContractError::Shape(serde_json::from_str::<u8>("x").expect_err("not a number"));
        assert!(shape.source().unwrap().is::<serde_json::Error>());
        let since = ContractError::Move {
            from: "a".to_owned(),
            to: "b".to_owned(),
            problem: MoveProblem::Since(NotAVersion {
                text: "x".to_owned(),
            }),
        };
        assert_eq!(
            since.source().unwrap().to_string(),
            "\"x\" is not a version"
        );
        assert_eq!(since.to_string(), "move a -> b: \"x\" is not a version");
        let comment = ContractError::Comment {
            path: "w.yml".to_owned(),
            source: VersionCommentError::UnknownPin {
                line: 1,
                action: "a/b".to_owned(),
                sha: "c".to_owned(),
            },
        };
        assert_eq!(
            comment.source().unwrap().to_string(),
            "line 1: no version known for a/b@c"
        );
        let pkl = ContractError::from(PklError::NotFound {
            binary: "pkl".to_owned(),
        });
        assert_eq!(pkl.source().unwrap().to_string(), pkl.to_string());
        let template = crate::template::render("t", "{{", &serde_json::Map::new()).unwrap_err();
        assert!(template.source().unwrap().is::<minijinja::Error>());
        let twice = ContractError::ListedTwice {
            path: "a".to_owned(),
        };
        assert!(twice.source().is_none());
    }
}
