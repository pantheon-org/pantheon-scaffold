//! Ported from `runner/test/builtins.test.ts`: the slice, three workflows and five verbatim files, rendered from the first builtins.

use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{
    asset_path, content, expect_pins, file, git_blob_sha, mode, paths, read, render, ungrouped,
    unpin, upstream_json, without_cargo_cache_step, without_cargo_deny_advisory_report,
    without_cargo_deny_cache_step, without_path_policy, workflow_path,
};
use scaffold_package_tests::{compare_workflows, parse_toml};
use serde_json::Value;
use std::sync::LazyLock;

static SLICE: LazyLock<Value> = LazyLock::new(|| render("slice"));

#[test]
fn the_slice_renders_the_three_workflows_seven_verbatim_files_and_no_external_file() {
    assert_eq!(
        paths(&SLICE),
        [
            ".github/deny.toml",
            ".github/scripts/cargo-deny-report.sh",
            ".github/scripts/cargo-deny.sh",
            ".github/scripts/changed-paths.sh",
            ".github/scripts/check-inline-scripts.sh",
            ".github/scripts/check-toolchain-version.sh",
            ".github/scripts/set-issue-fields.sh",
            workflow_path!("ci-inline-scripts.yml"),
            workflow_path!("ci-rust.yml"),
            workflow_path!("scan-cargo-deny.yml"),
            "rust-toolchain.toml",
        ]
    );
}

fn yml_equals_the_pinned_copy(name: &str) {
    let upstream = read(&format!(
        "crates/scaffold-package-tests/upstream/workflows/{name}.yml"
    ));
    let rendered = &ungrouped(content(&SLICE, &workflow_path(name)));
    let rendered = without_path_policy(&without_cargo_deny_cache_step(&without_cargo_cache_step(
        &without_cargo_deny_advisory_report(rendered),
    )));
    let result = compare_workflows(&unpin(&upstream), &unpin(&rendered)).unwrap();
    assert!(result.equal, "{:?}", result.differences);
    assert!(result.duplicate_keys.is_empty());
}

#[test]
fn cargo_deny_yml_equals_the_pinned_pantheon_adr_copy_under_the_p1_rule() {
    yml_equals_the_pinned_copy("cargo-deny");
}

#[test]
fn inline_scripts_yml_equals_the_pinned_pantheon_adr_copy_under_the_p1_rule() {
    yml_equals_the_pinned_copy("inline-scripts");
}

#[test]
fn rust_ci_yml_equals_the_pinned_pantheon_adr_copy_under_the_p1_rule() {
    yml_equals_the_pinned_copy("rust-ci");
}

fn script_is_the_asset_and_executable(name: &str) {
    let path = format!(".github/scripts/{name}.sh");
    assert_eq!(
        content(&SLICE, &path),
        read(&asset_path(&format!("{name}.sh")))
    );
    assert_eq!(mode(&SLICE, &path), "0755");
}

#[test]
fn cargo_deny_sh_is_byte_for_byte_the_asset_and_executable() {
    script_is_the_asset_and_executable("cargo-deny");
}

#[test]
fn check_inline_scripts_sh_is_byte_for_byte_the_asset_and_executable() {
    script_is_the_asset_and_executable("check-inline-scripts");
}

#[test]
fn check_toolchain_version_sh_is_byte_for_byte_the_asset_and_executable() {
    script_is_the_asset_and_executable("check-toolchain-version");
}

#[test]
fn deny_toml_renders_as_valid_toml_with_the_shared_licence_list_and_is_not_executable() {
    let toml = parse_toml(content(&SLICE, ".github/deny.toml"));
    let allow = toml["licenses"]["allow"]
        .as_array()
        .expect("licenses.allow");
    assert!(allow.iter().any(|l| l.as_str() == Some("Apache-2.0")));
    assert_eq!(mode(&SLICE, ".github/deny.toml"), "0644");
}

#[test]
fn rust_toolchain_toml_carries_the_one_toolchain_option() {
    assert_eq!(
        content(&SLICE, "rust-toolchain.toml"),
        concat!(
            "# The toolchain of this repository, for the shells and tools that go through rustup rather than mise;\n",
            "# .mise.toml pins the same version for mise. Without this file, cargo resolves whatever rustup `stable`\n",
            "# happens to be installed, which can be older than the lockfile needs.\n",
            "[toolchain]\n",
            "channel = \"1.96.1\"\n",
            "components = [\"rustfmt\", \"clippy\"]\n"
        )
    );
}

// #311: without the reason, the first person who wonders why the pin is repeated deletes one of the two copies.
#[test]
fn rust_toolchain_toml_says_why_it_repeats_the_mise_pin_and_is_still_the_toolchain_table() {
    let text = content(&SLICE, "rust-toolchain.toml");
    assert!(text.starts_with("# "), "{text}");
    assert!(text.contains(".mise.toml"), "{text}");
    assert!(text.contains("rustup"), "{text}");
    assert!(
        text.contains("[toolchain]\nchannel = \"1.96.1\"\n"),
        "{text}"
    );
}

#[test]
fn the_toolchain_option_reaches_both_workflows_that_install_it() {
    for name in ["cargo-deny", "rust-ci"] {
        assert!(
            content(&SLICE, &workflow_path(name)).contains("rustup toolchain install 1.96.1"),
            "{name}"
        );
    }
}

#[test]
fn the_slice_uses_no_escape_hatch() {
    assert_eq!(SLICE["escapeHatch"]["uses"], 0);
}

#[test]
fn the_pins_are_cache_checkout_and_rust_cache_at_their_release_tags() {
    expect_pins(
        &SLICE["pins"],
        &["Swatinem/rust-cache", "actions/cache", "actions/checkout"],
    );
}

/// The version `pkl/Tools.pkl` pins for cargo-deny.
fn tools_cargo_deny_version() -> String {
    let tools = read("pkl/Tools.pkl");
    regex::Regex::new(r#"(?m)^const cargoDeny: String = "([^"]+)"$"#)
        .expect("valid")
        .captures(&tools)
        .expect("Tools.pkl pins cargoDeny")[1]
        .to_string()
}

// #342: the binary is cached so a run compiles cargo-deny only on a cold cache, and the key names the version so a bump misses the cache.
#[test]
fn cargo_deny_caches_the_binary_under_its_version_before_the_check() {
    let text = content(&SLICE, workflow_path!("scan-cargo-deny.yml"));
    let version = tools_cargo_deny_version();
    let install = text
        .find("- name: Install Rust toolchain")
        .expect("install step");
    let cache = text.find("- name: Cache cargo-deny\n").expect("cache step");
    let check = text.find("- name: Check dependencies").expect("check step");
    assert!(install < cache && cache < check, "{text}");
    assert!(text.contains("path: ~/.cargo/bin/cargo-deny\n"), "{text}");
    assert!(
        text.contains(&format!("key: cargo-deny-{version}-${{{{ runner.os }}}}\n")),
        "{text}"
    );
}

// #342: the script installs the version it defaults to, and the cache key names the version Tools.pkl pins. If the two drift, every run
// restores a binary the script then rejects and compiles again, so the cache stops saving anything without failing.
#[test]
fn cargo_deny_sh_defaults_to_the_version_the_cache_key_names() {
    let script = content(&SLICE, ".github/scripts/cargo-deny.sh");
    let version = tools_cargo_deny_version();
    assert!(
        script.contains(&format!("VERSION=\"${{CARGO_DENY_VERSION:-{version}}}\"\n")),
        "{script}"
    );
}

#[test]
fn rust_ci_caches_cargo_right_after_the_toolchain_install() {
    let text = content(&SLICE, workflow_path!("ci-rust.yml"));
    let install = text
        .find("- name: Install Rust toolchain")
        .expect("install step");
    let cache = text.find("- name: Cache cargo\n").expect("cache step");
    let format = text.find("- name: Format check").expect("format step");
    assert!(install < cache && cache < format, "{text}");
    assert_eq!(text.matches("Swatinem/rust-cache@").count(), 1, "{text}");
}

/// Non-circular byte fidelity: the git blob hash of what pkl renders must equal the blob hash of the pinned upstream file. This is the
/// TypeScript tests for the files that are still byte for byte pantheon-adr's. `check-toolchain-version.sh` is no longer one of them:
/// it reads the rust pin from the owned `.mise.toml`, and neither is `rust-toolchain.toml`, which carries the comment that explains the
/// pin (#311), nor `cargo-deny.sh`, which passes the policy under `.github/` (#388); the tests below check those differences instead.
#[test]
fn each_verbatim_file_renders_byte_for_byte_as_the_pinned_pantheon_adr_file() {
    let blobs = upstream_json("blobs.json");
    let blobs = blobs.as_object().expect("blobs.json is an object");
    assert_eq!(blobs.len(), 2);
    for (name, blob) in blobs {
        // The blobs keep pantheon-adr's names; a consumer gets the policy under .github/ (ADR-0074).
        let path = if name == "deny.toml" {
            ".github/deny.toml"
        } else {
            name
        };
        // deny.toml's header names the workflow that reads it.
        // check-inline-scripts.sh no longer pipes into `grep -q` (#933); that one line is put back for the comparison.
        let text = ungrouped(content(&SLICE, path)).replace(
            "if ! grep -q 'mikefarah' <<< \"$(yq --version 2>&1)\"; then",
            "if ! yq --version 2>&1 | grep -q 'mikefarah'; then",
        );
        assert_eq!(git_blob_sha(&text), blob.as_str().unwrap(), "{path}");
        assert!(file(&SLICE, path).is_object());
    }
}

#[test]
fn check_toolchain_version_sh_reads_the_rust_pin_from_the_owned_mise_file_and_falls_back_for_this_repo()
 {
    let text = content(&SLICE, ".github/scripts/check-toolchain-version.sh");
    assert!(text.contains("mise_file=.mise.toml"), "{text}");
    assert!(text.contains("mise_file=mise.toml"), "{text}");
    assert!(text.contains("\"$mise_file\" | head -n 1"), "{text}");
    assert!(text.contains("expect \"$mise_file\""), "{text}");
}
