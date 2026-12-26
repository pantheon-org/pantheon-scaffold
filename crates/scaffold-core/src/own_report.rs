//! A repository that already posts its own report of the checks would get two once the `checks-summary` workflow is rendered (#561).
//! `migrate` says so and names the option that leaves the Builtin's out. Nothing is changed.

use crate::workflow_path;
use std::path::Path;

use crate::contract::Contract;

/// The workflow the `checks-summary` Builtin renders.
const SUMMARY: &str = workflow_path!("pr-checks-summary.yml");

/// How a workflow or its script writes a pull request comment.
const COMMENTS: [&str; 3] = ["create-or-update-comment", "gh pr comment", "/comments"];

/// One suggestion per workflow of the repository's own under `root` that comments a ✅ report, when the contract renders the summary.
#[must_use]
pub fn warnings(contract: &Contract, root: &Path) -> Vec<String> {
    if !contract.files.iter().any(|f| f.path == SUMMARY) {
        return Vec::new();
    }
    crate::duplicates::own_workflows(root)
        .into_iter()
        .filter(|path| !contract.files.iter().any(|f| &f.path == path))
        .filter(|path| posts_a_report(root, path))
        .map(|path| {
            format!(
                "{path} posts its own report of the checks, and {SUMMARY} would add a second: set `checksSummary = false` in the options of the scaffold config, or remove {path}"
            )
        })
        .collect()
}

/// Whether the workflow, with the scripts under `.github/scripts/` that it names, writes a comment holding a ✅.
fn posts_a_report(root: &Path, path: &str) -> bool {
    let Ok(mut text) = std::fs::read_to_string(root.join(path)) else {
        return false;
    };
    for script in scripts_named(&text) {
        text.push_str(&std::fs::read_to_string(root.join(script)).unwrap_or_default());
    }
    text.contains('✅') && COMMENTS.iter().any(|way| text.contains(way))
}

fn scripts_named(text: &str) -> Vec<String> {
    text.split(|c: char| c.is_whitespace() || c == '"' || c == '\'')
        .filter_map(|word| word.find(".github/scripts/").and_then(|at| word.get(at..)))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::workflow_path;

    use super::*;

    fn contract(paths: &[&str]) -> Contract {
        let files: Vec<serde_json::Value> = paths
            .iter()
            .map(|p| serde_json::json!({ "path": p, "content": "x", "class": "owned", "mode": "0644" }))
            .collect();
        crate::contract::parse_contract(&serde_json::json!({
            "schemaVersion": 4,
            "files": files,
            "pins": [],
            "escapeHatch": { "uses": 0, "constructs": 0 },
        }))
        .expect("a valid contract")
    }

    fn repo(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let full = dir.path().join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        dir
    }

    const HYGIENE: (&str, &str) = (
        workflow_path!("hygiene.yml"),
        "run: bash \".github/scripts/report.sh\"\nuses: peter-evans/create-or-update-comment@x\n",
    );

    #[test]
    fn a_workflow_whose_script_writes_a_tick_and_which_comments_is_named() {
        let dir = repo(&[HYGIENE, (".github/scripts/report.sh", "echo '✅ lint'\n")]);
        let found = warnings(&contract(&[SUMMARY]), dir.path());
        assert_eq!(found.len(), 1);
        assert!(
            found[0].starts_with(".github/workflows/hygiene.yml posts its own report"),
            "{found:?}"
        );
        assert!(found[0].contains("checksSummary = false"));
    }

    #[test]
    fn nothing_is_said_without_a_tick_without_a_comment_or_without_the_summary() {
        let no_tick = repo(&[HYGIENE, (".github/scripts/report.sh", "echo lint\n")]);
        assert!(warnings(&contract(&[SUMMARY]), no_tick.path()).is_empty());
        let no_comment = repo(&[(workflow_path!("a.yml"), "run: echo '✅'\n")]);
        assert!(warnings(&contract(&[SUMMARY]), no_comment.path()).is_empty());
        let both = repo(&[(workflow_path!("a.yml"), "run: gh pr comment 1 -b '✅'\n")]);
        assert_eq!(warnings(&contract(&[SUMMARY]), both.path()).len(), 1);
        assert!(warnings(&contract(&[]), both.path()).is_empty());
    }

    #[test]
    fn a_workflow_the_scaffold_renders_is_not_the_repositorys_own() {
        let dir = repo(&[(workflow_path!("a.yml"), "run: gh pr comment 1 -b '✅'\n")]);
        let rendered = contract(&[SUMMARY, workflow_path!("a.yml")]);
        assert!(warnings(&rendered, dir.path()).is_empty());
    }
}
