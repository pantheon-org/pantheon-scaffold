//! The agent skills a repository ships, found from its folders: `skills/<name>/SKILL.md` is an end-user skill, the product the
//! repository publishes, and `.agents/skills/<name>/SKILL.md` is a development skill, which helps the people working on the
//! repository and is not audited as a product. `init` and `migrate` use the first to set `skills` and `skillName`; `doctor`,
//! `check` and `render` warn when a repository ships one and renders no `audit-skill.yml` (docs/migrate.md#skills-the-repository-ships).
//! Reads the folders only; it never changes a verdict.

use crate::workflow_path;
use std::path::Path;

use crate::contract::Contract;

/// The workflow `options.skills` adds, and so the file that says whether the repository opted in.
const AUDIT_WORKFLOW: &str = workflow_path!("ci-audit-skill.yml");

/// The skills a repository's folders show, each list in name order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    /// `skills/<name>/SKILL.md`: what the repository ships to end users.
    pub product: Vec<String>,
    /// `.agents/skills/<name>/SKILL.md`: what the repository gives its own contributors.
    pub development: Vec<String>,
}

fn names_under(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().join("SKILL.md").is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    names.sort();
    names
}

/// The skills under `root`.
#[must_use]
pub fn detect(root: &Path) -> Found {
    Found {
        product: names_under(&root.join("skills")),
        development: names_under(&root.join(".agents").join("skills")),
    }
}

/// One warning when the repository ships an end-user skill and the contract renders no `audit-skill.yml`: nothing audits the skill.
/// The first audit grades the skill, so it can fail below B, and the warning says so.
#[must_use]
pub fn warnings(contract: &Contract, root: &Path) -> Vec<String> {
    let Some(name) = detect(root).product.into_iter().next() else {
        return Vec::new();
    };
    if contract.files.iter().any(|f| f.path == AUDIT_WORKFLOW) {
        return Vec::new();
    }
    vec![format!(
        "skills/{name}/SKILL.md is an agent skill this repository ships, and options.skills is off, so nothing audits it. Fix: add `skills = true` and `skillName = \"{name}\"` to options in scaffold.pkl, then render. The audit grades the skill, so the first run can fail below B (docs/migrate.md#skills-the-repository-ships)"
    )]
}

#[cfg(test)]
mod tests {
    use crate::workflow_path;

    use super::*;
    use crate::contract::parse_contract;
    use serde_json::json;

    fn skill(root: &Path, dir: &str) {
        let path = root.join(dir);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("SKILL.md"), "---\nname: x\n---\n").unwrap();
    }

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
    fn a_repository_with_no_skill_has_none() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(detect(dir.path()), Found::default());
    }

    #[test]
    fn an_end_user_skill_is_a_product_and_an_agents_skill_is_for_development() {
        let dir = tempfile::tempdir().unwrap();
        skill(dir.path(), "skills/x");
        skill(dir.path(), "skills/a");
        skill(dir.path(), ".agents/skills/dev");
        let found = detect(dir.path());
        assert_eq!(found.product, ["a", "x"]);
        assert_eq!(found.development, ["dev"]);
    }

    #[test]
    fn a_folder_without_a_skill_file_is_not_a_skill() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("skills/empty")).unwrap();
        std::fs::write(dir.path().join("skills/README.md"), "x").unwrap();
        assert_eq!(detect(dir.path()), Found::default());
    }

    #[test]
    fn a_skill_with_skills_off_warns_with_the_fix_and_the_grade() {
        let dir = tempfile::tempdir().unwrap();
        skill(dir.path(), "skills/x");
        let warnings = warnings(&contract(&["a.toml"]), dir.path());
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("skills/x/SKILL.md"), "{warnings:?}");
        assert!(
            warnings[0].contains("`skills = true` and `skillName = \"x\"`"),
            "{warnings:?}"
        );
        assert!(warnings[0].contains("below B"), "{warnings:?}");
    }

    #[test]
    fn a_repository_that_audits_its_skill_does_not_warn() {
        let dir = tempfile::tempdir().unwrap();
        skill(dir.path(), "skills/x");
        let contract = contract(&[workflow_path!("ci-audit-skill.yml")]);
        assert!(warnings(&contract, dir.path()).is_empty());
    }

    #[test]
    fn a_development_skill_alone_does_not_warn() {
        let dir = tempfile::tempdir().unwrap();
        skill(dir.path(), ".agents/skills/dev");
        assert!(warnings(&contract(&["a.toml"]), dir.path()).is_empty());
    }
}
