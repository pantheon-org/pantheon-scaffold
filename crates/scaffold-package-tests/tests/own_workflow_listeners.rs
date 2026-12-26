//! Every `workflow_run` listener of this repository waits for a workflow that exists. A name that matches none never fires, and
//! nothing else fails: the checks notice and the bot failure reports would only stay quiet.

use scaffold_core::paths::WORKFLOWS_DIR;
use scaffold_core::paths::WORKFLOWS_PREFIX;
use scaffold_package_tests::pkg::{read, root};

/// The one name no workflow here has: release-bump also waits for the name a consumer's own release workflow keeps (#392).
const ALLOWED: [(&str, &str); 1] = [("release-bump.yml", "release")];

fn unquote(value: &str) -> String {
    value
        .trim()
        .trim_matches(|c| c == '\'' || c == '"')
        .to_owned()
}

fn workflows() -> Vec<(String, String)> {
    std::fs::read_dir(root().join(WORKFLOWS_DIR))
        .expect("the workflows folder")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name.ends_with(".yml"))
        .map(|name| {
            let text = read(&format!("{WORKFLOWS_PREFIX}{name}"));
            (name, text)
        })
        .collect()
}

/// The names listed under `workflow_run: workflows:`.
fn listened(text: &str) -> Vec<String> {
    text.lines()
        .skip_while(|line| line.trim() != "workflow_run:")
        .skip_while(|line| line.trim() != "workflows:")
        .skip(1)
        .map_while(|line| line.trim().strip_prefix("- ").map(unquote))
        .collect()
}

#[test]
fn every_listened_workflow_exists() {
    let all = workflows();
    let names: Vec<String> = all
        .iter()
        .filter_map(|(_, text)| text.lines().find_map(|line| line.strip_prefix("name:")))
        .map(unquote)
        .collect();
    let mut seen = 0;
    for (file, text) in &all {
        for name in listened(text) {
            seen += 1;
            assert!(
                names.contains(&name) || ALLOWED.contains(&(file.as_str(), name.as_str())),
                "{file} waits for {name:?}, which no workflow is called"
            );
        }
    }
    assert!(seen > 10, "only {seen} listened names were read");
}
