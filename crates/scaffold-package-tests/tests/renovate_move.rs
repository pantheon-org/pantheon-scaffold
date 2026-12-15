//! The Preset `migrate` writes for a root `renovate.json5` (crates/scaffold-core/src/renovate_move.rs), evaluated against the package: its rules
//! reach the rendered `.github/renovate.json5`, the Builtin's own rules stay, and the result is valid JSON5 that Renovate can read.

use scaffold_core::renovate_move::{RENDERED, plan};
use scaffold_package_tests::pkg::{eval_with, file, root};

const OLD: &str = r#"// Renovate configuration.
{
  $schema: 'https://docs.renovatebot.com/renovate-schema.json',
  extends: ['config:recommended', ':dependencyDashboard'],

  // Mondays, UK time.
  timezone: 'Europe/London',
  schedule: ['* 6-9 * * 1'],

  packageRules: [
    {
      description: 'Group every minor and patch update and automerge it.',
      matchUpdateTypes: ['minor', 'patch'],
      groupName: 'non-major dependencies',
      // GitHub merges it once the checks are green.
      automerge: true,
    },
    {
      matchUpdateTypes: ['major'],
      reviewers: ['thoroc'],
    },
  ],
}
"#;

/// The rendered `.github/renovate.json5` of a repository whose old `renovate.json5` is `old`, with the Preset the move wrote applied.
fn rendered_after_move(old: &str) -> (scaffold_core::renovate_move::Move, String) {
    let root = root();
    let repo = tempfile::tempdir().unwrap();
    std::fs::write(repo.path().join("renovate.json5"), old).unwrap();
    let moved = plan(
        repo.path(),
        "renovate.json5",
        "presets/renovate.pkl",
        &format!("file://{}/pkl/GenFiles.pkl", root.display()),
        &format!("file://{}/pkl/Presets.pkl", root.display()),
    )
    .unwrap();
    std::fs::create_dir_all(repo.path().join("presets")).unwrap();
    std::fs::write(repo.path().join(&moved.preset.path), &moved.preset.text).unwrap();
    let config = repo.path().join("scaffold.pkl");
    std::fs::write(
        &config,
        format!(
            "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\nimport \"presets/renovate.pkl\" as preset0\n\
             options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; skills = false; binary = false }}\n\
             presets {{ \"presets/renovate.pkl\" }}\n\
             workflows {{ ...Builtins.standardWorkflows(options) }}\n\
             local standard = new Mapping {{\n  ...Builtins.standardFiles(options)\n  ...Builtins.baseFiles(options)\n  ...Builtins.toolingFiles(options)\n  ...Builtins.miseFiles(options)\n  ...Builtins.hkFiles(options)\n}}\n\
             files = preset0.apply(standard)\n",
            root = root.display()
        ),
    )
    .unwrap();
    let contract =
        eval_with(&config, false, RENDERED).expect("the config with the Preset evaluates");
    let content = file(&contract, RENDERED)["content"]
        .as_str()
        .expect("the file has content")
        .to_owned();
    (moved, content)
}

#[test]
fn the_rules_of_the_old_file_reach_the_rendered_one_beside_the_builtins() {
    let (moved, content) = rendered_after_move(OLD);
    moved
        .verify(&content)
        .expect("every part of the old file is in the render");
    assert!(
        content.contains(
            "      // GitHub merges it once the checks are green.\n      automerge: true,\n"
        ),
        "{content}"
    );
    assert!(
        content.contains("  // Mondays, UK time.\n  timezone: 'Europe/London',\n"),
        "{content}"
    );
    assert!(
        content.contains("  schedule: ['* 6-9 * * 1'],\n"),
        "{content}"
    );
    assert!(
        !content.contains("* 0-8 * * 1"),
        "the old schedule replaces the Builtin's: {content}"
    );
    assert!(
        content.contains("\"config:recommended\",\n    ':dependencyDashboard'\n"),
        "{content}"
    );
    assert!(
        content.contains("The files the scaffold renders: their pins move with the scaffold"),
        "the Builtin's own rules stay: {content}"
    );
    assert!(
        content.contains("\"semanticCommits\": \"enabled\""),
        "{content}"
    );
    let rules = content.find("\"packageRules\"").unwrap();
    assert!(
        content.find("timezone").unwrap() < rules,
        "settings come before the rules"
    );
    assert!(content.ends_with("    }\n  ]\n}\n"), "{content}");
}

#[test]
fn a_file_with_no_rules_and_no_settings_changes_nothing_in_the_render() {
    let (moved, content) = rendered_after_move(
        "{ $schema: 'https://docs.renovatebot.com/renovate-schema.json', extends: ['config:recommended'] }\n",
    );
    assert!(moved.carried.is_empty());
    moved.verify(&content).unwrap();
    assert!(content.contains("* 0-8 * * 1"));
}
