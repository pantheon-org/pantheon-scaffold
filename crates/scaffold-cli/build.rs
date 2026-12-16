//! Embeds the `migrate-repository` skill into the runner, so `pantheon-scaffold skill` works in a repository that has no
//! scaffold files yet, which is where a migration starts.
//!
//! The skill is stored once, under `.agents/skills/migrate-repository/` (the shared agent artifacts rule). This script walks
//! that tree and writes `$OUT_DIR/embedded_skill.rs`: the skill's name and a table of `(relative path, bytes)` entries.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const SKILL: &str = "migrate-repository";

fn main() {
    let manifest = PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets the manifest directory"),
    );
    let root = manifest
        .join("../../.agents/skills")
        .join(SKILL)
        .canonicalize()
        .expect("the skill folder exists at build time");

    let mut files = BTreeMap::new();
    collect(&root, &root, &mut files);

    let mut table = format!(
        "pub static EMBEDDED_SKILL_NAME: &str = {SKILL:?};\n\npub static EMBEDDED_SKILL_FILES: &[(&str, &[u8])] = &[\n"
    );
    for (relative, absolute) in &files {
        let absolute = absolute.to_str().expect("the path is UTF-8");
        table.push_str(&format!(
            "    ({relative:?}, include_bytes!({absolute:?})),\n"
        ));
        println!("cargo:rerun-if-changed={absolute}");
    }
    table.push_str("];\n");

    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets the output directory"));
    fs::write(out.join("embedded_skill.rs"), table).expect("the table is written");
    println!("cargo:rerun-if-changed={}", root.display());
}

/// Every regular file under `dir`, keyed by its forward-slash path relative to `root`.
fn collect(root: &Path, dir: &Path, files: &mut BTreeMap<String, PathBuf>) {
    for entry in fs::read_dir(dir).expect("the skill folder is readable") {
        let path = entry.expect("the entry is readable").path();
        if path.is_dir() {
            collect(root, &path, files);
        } else {
            let relative = path.strip_prefix(root).expect("the file is under the root");
            files.insert(
                relative
                    .to_str()
                    .expect("the path is UTF-8")
                    .replace('\\', "/"),
                path,
            );
        }
    }
}
