//! This repository's hand-written workflows share their setup through composite actions (#393), so mise-action and the Rust
//! toolchain are pinned in one place. Rendered workflows keep theirs in `pkl/Builtins/Shared.pkl`.

use scaffold_core::paths::WORKFLOWS_DIR;
use scaffold_core::paths::WORKFLOWS_PREFIX;
use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{read, root};
use serde_json::Value;

/// The hand-written workflows: those the manifest does not list.
fn hand_written() -> Vec<String> {
    let manifest: Value =
        serde_json::from_str(&read(".scaffold/manifest.json")).expect("the manifest is JSON");
    std::fs::read_dir(root().join(WORKFLOWS_DIR))
        .expect("the workflows folder")
        .map(|entry| entry.expect("an entry").file_name())
        .map(|name| format!("{WORKFLOWS_PREFIX}{}", name.to_string_lossy()))
        .filter(|path| path.ends_with(".yml") && manifest["files"].get(path).is_none())
        .collect()
}

#[test]
fn hand_written_workflows_set_up_mise_and_rust_through_the_composite_actions() {
    let workflows = hand_written();
    assert!(!workflows.is_empty());
    for path in workflows {
        let text = read(&path);
        let direct = text.matches("uses: jdx/mise-action@").count();
        // `verify-release` sets mise up before it checks anything out, so no local action exists there yet.
        let allowed = usize::from(path == workflow_path!("release.yml"));
        assert_eq!(direct, allowed, "{path}");
        assert!(!text.contains("rustup toolchain install"), "{path}");
    }
}

#[test]
fn the_rust_action_takes_its_version_from_rust_toolchain_toml() {
    let action = read(".github/actions/setup-rust/action.yml");
    assert!(action.contains("rust-toolchain.toml"), "{action}");
    assert!(action.contains(r#"rustup default "$channel""#), "{action}");
}

#[test]
fn the_setup_actions_are_owned_by_the_scaffold_and_pinned_from_pins_pkl() {
    let manifest: Value =
        serde_json::from_str(&read(".scaffold/manifest.json")).expect("the manifest is JSON");
    let pins = read("pkl/Pins.pkl");
    let renovate = read(".github/renovate.json5");
    for name in ["setup-mise", "setup-rust", "mitts", "download-tool"] {
        let path = format!(".github/actions/{name}/action.yml");
        assert_eq!(manifest["files"][&path]["class"], "owned", "{path}");
        assert!(renovate.contains(&format!("\"{path}\"")), "{path}");
        for line in read(&path).lines() {
            let Some((_, used)) = line.split_once("uses: ") else {
                continue;
            };
            // `actions/cache/restore` is a folder of the pinned `actions/cache`.
            let (_, sha) = used.split_once('@').expect("a pinned action");
            let sha = sha.split_whitespace().next().expect("a commit");
            assert!(pins.contains(&format!("sha = \"{sha}\"")), "{path}: {used}");
        }
    }
}
