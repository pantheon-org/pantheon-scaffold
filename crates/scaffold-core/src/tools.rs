//! The linters and formatters a repository already uses, and the Builtin each one stands in for.
//!
//! The scaffold ships `rumdl` for Markdown, and opt-in Builtins for the two tools below (`options.markdownlint`, `options.biome`). A repository
//! that already runs one of them keeps it: `init` and `migrate` turn the option on, which makes the scaffold run that tool and, for
//! markdownlint, leaves `rumdl` out, instead of adding a second tool beside it. They offer the move to `rumdl`, the scaffold's default, and
//! never make it (ADR-0101). The table is the matrix of recognised tools; a row with no
//! option is recognised and reported, and renders nothing. Some of those have no configuration file a repository must write, so they are also
//! recognised by the command or the action a workflow runs (#766).

use std::fmt;
use std::path::Path;

use crate::contract::Contract;
use crate::duplicates::{OwnWorkflow, read_own_workflows};

/// One tool the runner recognises by a configuration file, or by what a workflow runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tool {
    /// What the tool does: `markdown lint`, `typescript lint and format`.
    pub kind: &'static str,
    /// The tool's name as people say it.
    pub name: &'static str,
    /// Its configuration files, as paths from the root; any one of them means the repository uses it.
    pub configs: &'static [&'static str],
    /// The commands that run it in a workflow, for a tool that is only reported.
    pub commands: &'static [&'static str],
    /// The `owner/repo` of the actions that run it, for a tool that is only reported.
    pub actions: &'static [&'static str],
    /// The option (`options.<name>`) that has the scaffold run this tool, written as `<name> = true` into the generated `scaffold.pkl`.
    pub option: Option<&'static str>,
    /// The Builtin this tool replaces, which the option leaves out.
    pub replaces: Option<&'static str>,
    /// The file that Builtin renders, which a repository using this tool does not want.
    pub replaces_file: Option<&'static str>,
}

/// The matrix of tools the runner recognises.
pub const TOOLS: &[Tool] = &[
    Tool {
        kind: "markdown lint",
        name: "markdownlint",
        configs: &[
            ".markdownlint.json",
            ".markdownlint.jsonc",
            ".markdownlint.yaml",
            ".markdownlint.yml",
            ".markdownlint-cli2.jsonc",
            ".markdownlint-cli2.yaml",
            ".markdownlint-cli2.cjs",
            ".markdownlintrc",
        ],
        commands: &[],
        actions: &[],
        option: Some("markdownlint"),
        replaces: Some("rumdl"),
        replaces_file: Some(".rumdl.toml"),
    },
    Tool {
        kind: "typescript lint and format",
        name: "Biome",
        configs: &["biome.json", "biome.jsonc"],
        commands: &[],
        actions: &[],
        option: Some("biome"),
        replaces: None,
        replaces_file: None,
    },
    Tool {
        kind: "typescript format",
        name: "Prettier",
        configs: &[
            ".prettierrc",
            ".prettierrc.json",
            ".prettierrc.yaml",
            ".prettierrc.yml",
            ".prettierrc.js",
            ".prettierrc.cjs",
            ".prettierrc.mjs",
            "prettier.config.js",
            "prettier.config.cjs",
            "prettier.config.mjs",
        ],
        commands: &[],
        actions: &[],
        option: None,
        replaces: None,
        replaces_file: None,
    },
    Tool {
        kind: "typescript lint",
        name: "ESLint",
        configs: &[
            ".eslintrc",
            ".eslintrc.json",
            ".eslintrc.js",
            ".eslintrc.cjs",
            ".eslintrc.yaml",
            ".eslintrc.yml",
            "eslint.config.js",
            "eslint.config.mjs",
            "eslint.config.cjs",
            "eslint.config.ts",
        ],
        commands: &[],
        actions: &[],
        option: None,
        replaces: None,
        replaces_file: None,
    },
    Tool {
        kind: "spelling",
        name: "typos",
        configs: &["typos.toml", "_typos.toml", ".typos.toml"],
        commands: &["typos"],
        actions: &["crate-ci/typos"],
        option: None,
        replaces: None,
        replaces_file: None,
    },
    Tool {
        kind: "toml lint and format",
        name: "taplo",
        configs: &["taplo.toml", ".taplo.toml"],
        commands: &["taplo"],
        actions: &[],
        option: None,
        replaces: None,
        replaces_file: None,
    },
    Tool {
        kind: "rust unused dependencies",
        name: "cargo-machete",
        configs: &[],
        commands: &["cargo machete", "cargo-machete"],
        actions: &["bnjbvr/cargo-machete"],
        option: None,
        replaces: None,
        replaces_file: None,
    },
    Tool {
        kind: "rust test runner",
        name: "cargo-nextest",
        configs: &[".config/nextest.toml"],
        commands: &["cargo nextest", "cargo-nextest", "cargo llvm-cov nextest"],
        actions: &[],
        option: None,
        replaces: None,
        replaces_file: None,
    },
    Tool {
        kind: "rust coverage",
        name: "cargo-llvm-cov",
        configs: &[],
        commands: &[
            "cargo llvm-cov",
            "cargo-llvm-cov",
            "cargo +nightly llvm-cov",
        ],
        actions: &[],
        option: None,
        replaces: None,
        replaces_file: None,
    },
];

/// The file that showed a tool is in use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// Its configuration file.
    Config(&'static str),
    /// A workflow that runs it, as a path from the root.
    Workflow(String),
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(path) => f.write_str(path),
            Self::Workflow(path) => f.write_str(path),
        }
    }
}

/// A recognised tool and the file that showed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub tool: Tool,
    pub source: Source,
}

/// The recognised tools this repository configures or runs in a workflow, in the order of [`TOOLS`]. A configuration file is named
/// before a workflow.
#[must_use]
pub fn detect(root: &Path) -> Vec<Found> {
    let workflows = read_own_workflows(root);
    TOOLS
        .iter()
        .filter_map(|tool| {
            source(tool, root, &workflows).map(|source| Found {
                tool: *tool,
                source,
            })
        })
        .collect()
}

fn source(tool: &Tool, root: &Path, workflows: &[OwnWorkflow]) -> Option<Source> {
    tool.configs
        .iter()
        .find(|config| root.join(config).is_file())
        .map(|config| Source::Config(config))
        .or_else(|| {
            workflows
                .iter()
                .find(|workflow| workflow.runs(tool.commands, tool.actions))
                .map(|workflow| Source::Workflow(workflow.path.clone()))
        })
}

/// The options to turn on because the repository already has the tool they run, each named once and in name order.
#[must_use]
pub fn enabled(found: &[Found]) -> Vec<String> {
    let names: std::collections::BTreeSet<&str> =
        found.iter().filter_map(|f| f.tool.option).collect();
    names.into_iter().map(str::to_owned).collect()
}

/// One warning for each tool the repository uses whose Builtin the contract still renders: two tools of one kind, with the way out.
/// Reads only the root's config files and the contract; it never changes a verdict.
#[must_use]
pub fn warnings(contract: &Contract, root: &Path) -> Vec<String> {
    detect(root)
        .iter()
        .filter_map(|found| {
            let (option, builtin, file) = (
                found.tool.option?,
                found.tool.replaces?,
                found.tool.replaces_file?,
            );
            contract.files.iter().any(|f| f.path == file).then(|| {
                format!(
                    "{name} ({config}) and the scaffold's {builtin} both do {}. Fix: move to {builtin}, the scaffold's default: fix what it reports, then remove {config} and what runs {name}. Or keep {name}: add `{option} = true` to options in the scaffold config, which leaves {builtin} out, then render (docs/migrate.md#tools-the-repository-already-uses)",
                    found.tool.kind,
                    name = found.tool.name,
                    config = found.source,
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::parse_contract;
    use crate::testutil::put;
    use crate::workflow_path;
    use serde_json::json;

    fn contract(paths: &[&str]) -> Contract {
        let files: Vec<_> = paths
            .iter()
            .map(|p| json!({"path": p, "class": "owned", "mode": "0644", "content": "x"}))
            .collect();
        parse_contract(&json!({
            "schemaVersion": 4, "files": files, "pins": [],
            "escapeHatch": {"uses": 0, "constructs": 0}
        }))
        .expect("a valid contract")
    }

    #[test]
    fn two_tools_of_one_kind_warn_with_the_way_out_and_one_alone_does_not() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ".markdownlint.yaml", "default: true\n");
        let both = warnings(&contract(&[".rumdl.toml"]), dir.path());
        assert_eq!(both.len(), 1);
        assert!(
            both[0].contains("markdownlint (.markdownlint.yaml) and the scaffold's rumdl"),
            "{both:?}"
        );
        let at = |part: &str| {
            both[0]
                .find(part)
                .unwrap_or_else(|| panic!("{part}: {both:?}"))
        };
        assert!(
            at("move to rumdl, the scaffold's default") < at("`markdownlint = true`"),
            "{both:?}"
        );
        assert!(warnings(&contract(&["mise.toml"]), dir.path()).is_empty());
        let bare = tempfile::tempdir().unwrap();
        assert!(warnings(&contract(&[".rumdl.toml"]), bare.path()).is_empty());
    }

    fn names(found: &[Found]) -> Vec<&'static str> {
        found.iter().map(|f| f.tool.name).collect()
    }

    #[test]
    fn a_repository_with_none_of_them_has_nothing_to_report() {
        let dir = tempfile::tempdir().unwrap();
        assert!(detect(dir.path()).is_empty());
        assert!(enabled(&[]).is_empty());
    }

    #[test]
    fn each_tool_is_found_by_its_config_file_and_reports_which_one() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "biome.json", "{}");
        put(dir.path(), ".markdownlint.yaml", "default: true\n");
        put(dir.path(), "eslint.config.mjs", "export default [];\n");
        let found = detect(dir.path());
        assert_eq!(names(&found), ["markdownlint", "Biome", "ESLint"]);
        assert_eq!(found[0].source, Source::Config(".markdownlint.yaml"));
    }

    #[test]
    fn a_rust_tool_is_found_by_its_config_file() {
        for (config, name) in [
            ("typos.toml", "typos"),
            ("_typos.toml", "typos"),
            (".typos.toml", "typos"),
            ("taplo.toml", "taplo"),
            (".taplo.toml", "taplo"),
            (".config/nextest.toml", "cargo-nextest"),
        ] {
            let dir = tempfile::tempdir().unwrap();
            put(dir.path(), config, "");
            let found = detect(dir.path());
            assert_eq!(names(&found), [name], "{config}");
            assert_eq!(found[0].source, Source::Config(config));
        }
    }

    #[test]
    fn a_rust_tool_is_found_by_what_a_workflow_runs() {
        for (step, name) in [
            ("uses: crate-ci/typos@v1", "typos"),
            ("run: typos --diff", "typos"),
            ("run: taplo fmt --check", "taplo"),
            ("uses: bnjbvr/cargo-machete@main", "cargo-machete"),
            ("run: cargo machete crates", "cargo-machete"),
            ("run: cargo-machete", "cargo-machete"),
            ("run: cargo nextest run --locked", "cargo-nextest"),
            ("run: cargo llvm-cov --workspace", "cargo-llvm-cov"),
            ("run: cargo +nightly llvm-cov --branch", "cargo-llvm-cov"),
        ] {
            let dir = tempfile::tempdir().unwrap();
            put(
                dir.path(),
                workflow_path!("ci.yml"),
                &format!("jobs:\n  a:\n    steps:\n      - {step}\n"),
            );
            let found = detect(dir.path());
            assert_eq!(names(&found), [name], "{step}");
            assert_eq!(
                found[0].source,
                Source::Workflow(workflow_path!("ci.yml").to_owned())
            );
        }
    }

    #[test]
    fn coverage_under_nextest_is_both_tools() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            workflow_path!("ci.yml"),
            "jobs:\n  a:\n    steps:\n      - run: cargo llvm-cov nextest --workspace\n",
        );
        assert_eq!(
            names(&detect(dir.path())),
            ["cargo-nextest", "cargo-llvm-cov"]
        );
    }

    #[test]
    fn a_config_file_is_named_before_a_workflow_and_the_first_workflow_before_the_next() {
        let dir = tempfile::tempdir().unwrap();
        let both = "jobs:\n  a:\n    steps:\n      - run: typos\n      - run: cargo machete\n";
        put(dir.path(), workflow_path!("b.yml"), both);
        put(dir.path(), workflow_path!("a.yml"), both);
        put(dir.path(), "_typos.toml", "");
        let sources: Vec<String> = detect(dir.path())
            .iter()
            .map(|f| f.source.to_string())
            .collect();
        assert_eq!(sources, ["_typos.toml", workflow_path!("a.yml")]);
    }

    #[test]
    fn a_workflow_that_only_mentions_a_tool_or_cannot_be_read_finds_nothing() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            workflow_path!("ci.yml"),
            "jobs:\n  a:\n    steps:\n      - run: |\n          # cargo machete ran here\n          cat _typos.toml taplo.toml\n          cargo test\n",
        );
        put(dir.path(), workflow_path!("broken.yml"), "jobs: [\n");
        assert!(detect(dir.path()).is_empty());
    }

    #[test]
    fn a_tool_with_an_option_is_found_by_its_config_file_only() {
        // The warning tells the person to remove the source, which must not be a workflow.
        for tool in TOOLS.iter().filter(|t| t.option.is_some()) {
            assert!(
                tool.commands.is_empty() && tool.actions.is_empty(),
                "{}",
                tool.name
            );
        }
    }

    #[test]
    fn a_folder_with_a_config_name_is_not_a_config() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("biome.json")).unwrap();
        assert!(detect(dir.path()).is_empty());
    }

    #[test]
    fn a_tool_with_an_option_turns_it_on_once_and_one_without_turns_nothing_on() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ".prettierrc", "{}");
        assert!(enabled(&detect(dir.path())).is_empty());
        put(dir.path(), "biome.json", "{}");
        put(dir.path(), ".markdownlint.json", "{}");
        put(dir.path(), ".markdownlintrc", "{}");
        assert_eq!(enabled(&detect(dir.path())), ["biome", "markdownlint"]);
    }

    #[test]
    fn every_option_the_matrix_turns_on_is_an_option_of_the_package() {
        let config = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pkl/Config.pkl"),
        )
        .unwrap();
        for name in TOOLS.iter().filter_map(|t| t.option) {
            assert!(
                config.contains(&format!("  {name}: Boolean = false")),
                "{name}"
            );
        }
        let presence = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pkl/Presence.pkl"),
        )
        .unwrap();
        for name in TOOLS.iter().filter_map(|t| t.replaces) {
            assert!(presence.contains(&format!("\"{name}\"")), "{name}");
        }
    }
}
