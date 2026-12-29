//! The linters and formatters a repository already uses, and the Builtin each one stands in for.
//!
//! The scaffold ships `rumdl` for Markdown, and opt-in Builtins for the two tools below (`options.markdownlint`, `options.biome`). A repository
//! that already runs one of them keeps it: `init` and `migrate` turn the option on, which makes the scaffold run that tool and, for
//! markdownlint, leaves `rumdl` out, instead of adding a second tool beside it. They offer the move to `rumdl`, the scaffold's default, and
//! never make it (ADR-0101). The table is the matrix of recognised tools; a row with no
//! option is recognised and reported, and renders nothing.

use std::path::Path;

use crate::contract::Contract;

/// One tool the runner recognises by a configuration file at the repository root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tool {
    /// What the tool does: `markdown lint`, `typescript lint and format`.
    pub kind: &'static str,
    /// The tool's name as people say it.
    pub name: &'static str,
    /// Its configuration files at the root; any one of them means the repository uses it.
    pub configs: &'static [&'static str],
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
        option: Some("markdownlint"),
        replaces: Some("rumdl"),
        replaces_file: Some(".rumdl.toml"),
    },
    Tool {
        kind: "typescript lint and format",
        name: "Biome",
        configs: &["biome.json", "biome.jsonc"],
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
        option: None,
        replaces: None,
        replaces_file: None,
    },
];

/// A recognised tool and the file that showed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub tool: Tool,
    pub config: &'static str,
}

/// The recognised tools this repository's root configures, in the order of [`TOOLS`].
#[must_use]
pub fn detect(root: &Path) -> Vec<Found> {
    TOOLS
        .iter()
        .filter_map(|tool| {
            tool.configs
                .iter()
                .find(|config| root.join(config).is_file())
                .map(|config| Found {
                    tool: *tool,
                    config,
                })
        })
        .collect()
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
                    config = found.config,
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
        assert_eq!(found[0].config, ".markdownlint.yaml");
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
