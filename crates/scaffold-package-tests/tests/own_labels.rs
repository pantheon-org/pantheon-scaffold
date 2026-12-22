//! This repository's own `tech-debt` label (#452): `presets/labels.pkl` appends it to `.github/labels.txt` so `sync-labels`
//! creates it here, while the `sync-labels` Builtin stays unchanged for consumers.

use std::sync::LazyLock;

use scaffold_package_tests::pkg::{content, eval, render, root};
use serde_json::Value;

const LABELS: &str = ".github/labels.txt";
const TECH_DEBT: &str =
    "tech-debt|5319e7|Work that makes the project easier to maintain, with no change in behaviour";

static ROOT_CONTRACT: LazyLock<Value> =
    LazyLock::new(|| eval(&root().join(".scaffold/config.pkl")).unwrap_or_else(|e| panic!("{e}")));

#[test]
fn this_repository_renders_the_tech_debt_label_through_its_own_preset() {
    let labels = content(&ROOT_CONTRACT, LABELS);
    assert_eq!(
        labels
            .lines()
            .filter(|line| line.starts_with("tech-debt|"))
            .collect::<Vec<_>>(),
        [TECH_DEBT],
        "{labels}"
    );
}

#[test]
fn the_sync_labels_builtin_does_not_give_consumers_the_label() {
    let contract = render("workflows-a");
    let labels = content(&contract, LABELS);
    assert!(!labels.contains("tech-debt"), "{labels}");
}
