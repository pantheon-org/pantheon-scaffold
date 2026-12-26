//! Which of this repository's crates may depend on which (ADR-0078, #869). Cargo refuses a cycle and accepts every other edge, so the
//! allowed ones are listed here and compared with the manifests, as `cargo metadata` reads them.

use std::process::Command;

use scaffold_package_tests::pkg::root;
use serde_json::{Value, json};

/// Each crate that may depend on another crate of this repository, with the ones it may depend on. A crate that is not here may
/// depend on none. A new edge is a deliberate change to this list and to the Repository Map in `AGENTS.md`.
const ALLOWED: &[(&str, &[&str])] = &[
    ("scaffold-cli", &["scaffold-core"]),
    ("scaffold-release", &["scaffold-core"]),
    ("scaffold-package-tests", &["scaffold-cli", "scaffold-core"]),
    ("scaffold-reporter-worker", &["scaffold-reporter-verify"]),
];

/// The root workspace, and the reporter Worker, which the root workspace excludes.
const MANIFESTS: [&str; 2] = ["Cargo.toml", "crates/scaffold-reporter-worker/Cargo.toml"];

/// The packages of the workspace a manifest belongs to. `cargo` comes from the `PATH`: under Mitts the `CARGO` variable names Mitts.
fn packages(manifest: &str) -> Vec<Value> {
    let output = Command::new("cargo")
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .arg("--manifest-path")
        .arg(root().join(manifest))
        .output()
        .expect("cargo runs");
    assert!(
        output.status.success(),
        "cargo metadata for {manifest}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut metadata: Value =
        serde_json::from_slice(&output.stdout).expect("cargo metadata prints JSON");
    match metadata["packages"].take() {
        Value::Array(packages) => packages,
        other => panic!("cargo metadata for {manifest} has no packages: {other}"),
    }
}

/// What is wrong between the path dependencies of the packages, of every kind, and the allowed list: each edge that is not on the
/// list, and each name on the list that is not a package.
fn violations(packages: &[Value], allowed: &[(&str, &[&str])]) -> Vec<String> {
    let mut found = Vec::new();
    for package in packages {
        let name = text(package, "name");
        let may_use = allowed
            .iter()
            .find(|(from, _)| *from == name)
            .map_or(&[][..], |(_, to)| *to);
        let dependencies = package["dependencies"]
            .as_array()
            .unwrap_or_else(|| panic!("{name} has no dependencies array: {package}"));
        for dependency in dependencies.iter().filter(|d| d["path"].is_string()) {
            // `name` is the crate's own name, also when the manifest renames the dependency.
            let target = text(dependency, "name");
            if !may_use.contains(&target) {
                let kind = dependency["kind"].as_str().unwrap_or("normal");
                found.push(format!(
                    "{name} must not depend on {target} ({kind} dependency)"
                ));
            }
        }
    }
    for listed in allowed
        .iter()
        .flat_map(|(from, to)| std::iter::once(from).chain(*to))
    {
        if !packages.iter().any(|p| p["name"] == *listed) {
            found.push(format!(
                "the allowed list names {listed}, which is not a crate"
            ));
        }
    }
    found
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("no `{key}` in {value}"))
}

/// A package as `cargo metadata` prints it, with the fields the check reads.
fn package(name: &str, dependencies: &[Value]) -> Value {
    json!({ "name": name, "dependencies": dependencies })
}

fn path_dependency(name: &str, kind: Option<&str>) -> Value {
    json!({ "name": name, "kind": kind, "path": format!("/repo/crates/{name}") })
}

#[test]
fn every_crate_depends_only_on_the_crates_it_may() {
    let packages: Vec<Value> = MANIFESTS.into_iter().flat_map(packages).collect();
    let found = violations(&packages, ALLOWED);
    assert!(
        found.is_empty(),
        "{}\nFix the manifest, or change ALLOWED in this test and the Repository Map in AGENTS.md (ADR-0078).",
        found.join("\n")
    );
}

#[test]
fn an_edge_off_the_list_is_reported_with_both_crates_whatever_its_kind() {
    for (kind, label) in [
        (None, "normal"),
        (Some("dev"), "dev"),
        (Some("build"), "build"),
    ] {
        let packages = [
            package("core", &[]),
            package("cli", &[path_dependency("core", None)]),
            package("release", &[path_dependency("cli", kind)]),
        ];
        assert_eq!(
            violations(&packages, &[("cli", &["core"])]),
            [format!(
                "release must not depend on cli ({label} dependency)"
            )]
        );
    }
}

#[test]
fn a_dependency_from_a_registry_is_not_an_edge() {
    let registry = json!({ "name": "regex", "kind": null, "source": "registry+https://github.com/rust-lang/crates.io-index" });
    assert_eq!(violations(&[package("cli", &[registry])], &[]), [""; 0]);
}

#[test]
fn a_name_on_the_list_that_is_not_a_crate_is_reported_on_either_side() {
    let packages = [package("cli", &[])];
    assert_eq!(
        violations(&packages, &[("gone", &["cli"]), ("cli", &["missing"])]),
        [
            "the allowed list names gone, which is not a crate",
            "the allowed list names missing, which is not a crate",
        ]
    );
}
