//! A comment or hint in a rendered file names only workflows and config files that the same render writes (#1037).

use regex::Regex;
use scaffold_package_tests::pkg::{eval, paths, read, root, workflow_path};

#[test]
fn no_rendered_comment_or_hint_names_a_file_that_is_not_there() {
    let dir = tempfile::tempdir_in(root().join("crates/scaffold-package-tests/fixtures")).unwrap();
    let config = dir.path().join("scaffold.pkl");
    std::fs::write(
        &config,
        "amends \"../../../../pkl/Config.pkl\"\n\
         import \"../../../../pkl/Builtins.pkl\"\n\
         options { ecosystem = \"rust\"; toolchain = \"1.96.1\"; binary = true; crateName = \"demo\"; skills = true; skillName = \"demo\"; runnerVersion = \"0.13.1\" }\n\
         workflows { ...Builtins.standardWorkflows(options) }\n\
         files {\n  ...Builtins.standardFiles(options)\n  ...Builtins.baseFiles(options)\n  ...Builtins.toolingFiles(options)\n  ...Builtins.miseFiles(options)\n  ...Builtins.hkFiles(options)\n}\n",
    )
    .unwrap();
    let contract = eval(&config).unwrap();
    let rendered = paths(&contract);

    // Every workflow file name the package has ever used: the current one and the key, which was the old one.
    let table = read("pkl/WorkflowNames.pkl");
    let entry = Regex::new(r#""([^"]+)", new Entry \{ file = "([^"]+)""#).unwrap();
    let absent: Vec<String> = entry
        .captures_iter(&table)
        .flat_map(|c| [c[1].to_owned(), c[2].to_owned()])
        .filter(|name| !rendered.contains(&format!(".github/workflows/{name}.yml")))
        .filter(|name| rendered.contains(&workflow_path("analysis")) || name != "analysis")
        .collect();
    let named = Regex::new(&format!(
        r"(?:^|[\s(`]|workflows/)({})\.yml\b",
        absent.join("|")
    ))
    .unwrap();

    let mut stale = Vec::new();
    for file in contract["files"].as_array().unwrap() {
        let path = file["path"].as_str().unwrap();
        // It reads whichever of two layouts a repository has, so it names the files of both.
        if path == ".github/scripts/check-toolchain-version.sh" {
            continue;
        }
        for line in file["content"].as_str().unwrap_or_default().lines() {
            let comment = line.split_once('#').map_or("", |(_, c)| c);
            if named.is_match(comment) || line.contains("render scaffold.pkl") {
                stale.push(format!("{path}: {}", line.trim()));
            }
        }
    }
    assert!(stale.is_empty(), "{}", stale.join("\n"));
}
