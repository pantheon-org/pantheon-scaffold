//! The shared agent artifacts: rules live once under `.agents/rules/`, the root `AGENTS.md` is the common file, and every agent's
//! entry point reaches the same rules. A new rule that is not wired into `AGENTS.md` and `CLAUDE.md` fails here instead of being
//! silently missed by one agent.

use std::fs;

use scaffold_package_tests::pkg::{read, root};

/// OpenCode's project config. It sits beside the folder OpenCode already reads (#390).
const OPENCODE: &str = ".opencode/opencode.jsonc";

fn rules() -> Vec<String> {
    let dir = root().join(".agents/rules");
    let mut names: Vec<String> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "md"))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn is_symlink(relative: &str) -> bool {
    fs::symlink_metadata(root().join(relative))
        .unwrap_or_else(|e| panic!("{relative}: {e}"))
        .file_type()
        .is_symlink()
}

#[test]
fn the_root_agents_file_is_the_common_file_and_not_a_symlink() {
    let metadata = fs::symlink_metadata(root().join("AGENTS.md")).expect("AGENTS.md exists");
    assert!(
        metadata.file_type().is_file(),
        "AGENTS.md must be the common file at the root, not a symlink"
    );
    let text = read("AGENTS.md");
    assert!(text.contains("## Rules"), "{text}");
}

#[test]
fn every_rule_under_agents_rules_is_reachable_by_every_agent() {
    let rules = rules();
    assert!(!rules.is_empty(), ".agents/rules holds no rule");
    let agents = read("AGENTS.md");
    let claude = read("CLAUDE.md");
    let opencode = read(OPENCODE);
    assert!(
        claude.contains("@AGENTS.md"),
        "CLAUDE.md must import the common AGENTS.md"
    );
    assert!(
        opencode.contains("\".agents/rules/*.md\""),
        ".opencode/opencode.jsonc must load every rule with the glob"
    );
    for rule in rules {
        let path = format!(".agents/rules/{rule}");
        assert!(
            agents.contains(&format!("({path})")),
            "AGENTS.md does not link {path}"
        );
    }
}

#[test]
fn the_tool_specific_directories_are_symlinks_to_the_shared_artifact_directories() {
    for (link, target) in [
        (".claude/rules", ".agents/rules"),
        (".claude/skills", ".agents/skills"),
        (".claude/agents", ".agents/agents"),
        (".opencode/agents", ".agents/agents"),
    ] {
        assert!(is_symlink(link), "{link} must be a symlink");
        let resolved = fs::canonicalize(root().join(link)).expect("the target exists");
        assert_eq!(
            resolved,
            fs::canonicalize(root().join(target)).expect("the target exists"),
            "{link} must point at {target}"
        );
    }
    for dir in [".agents/rules", ".agents/skills", ".agents/agents"] {
        assert!(root().join(dir).is_dir(), "{dir} must exist");
    }
}

#[test]
fn opencode_worktrees_live_in_an_ignored_project_directory() {
    let opencode = read(OPENCODE);
    assert!(
        opencode.contains("\"worktree\"") && opencode.contains("\".opencode/worktrees\""),
        ".opencode/opencode.jsonc must set worktree.directory to .opencode/worktrees"
    );
    let gitignore = read(".gitignore");
    assert!(
        gitignore
            .lines()
            .any(|line| line.trim() == ".opencode/worktrees/"),
        ".gitignore must ignore .opencode/worktrees/: a worktree there is a full checkout"
    );
}

/// OpenCode resolves a `./` plugin path from the folder of the config file, not from the project root.
#[test]
fn every_local_opencode_plugin_path_resolves_from_the_config_folder() {
    let opencode = read(OPENCODE);
    let paths: Vec<&str> = opencode
        .split("\"package\": \"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .filter(|path| path.starts_with('.'))
        .collect();
    assert!(!paths.is_empty(), "{OPENCODE} names no local plugin");
    for path in paths {
        let package = root().join(".opencode").join(path).join("package.json");
        assert!(
            package.is_file(),
            "{OPENCODE}: {path} is not a plugin package"
        );
    }
    assert!(
        !root().join("opencode.jsonc").exists(),
        "opencode.jsonc is back at the root"
    );
}
