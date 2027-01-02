//! Ported from `runner/test/package-uri.test.ts`: what a package loaded from a package URI reports, and that the runner can read its version
//! from it. The real package is built, served locally in place of GitHub (as spike S.1 did) and a consumer file is rendered through it.

use scaffold_core::preflight::package_version_of;
use scaffold_package_tests::package::build_package;
use scaffold_package_tests::pkg::{eval, fixture, pkl_project_version, root};
use scaffold_package_tests::repo::temp_dir;
use scaffold_package_tests::serve::{Server, serve_folder};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

struct Package {
    out: PathBuf,
    server: Server,
}

/// The package, built once for this file and served for as long as the tests run.
fn package() -> &'static Package {
    static PACKAGE: OnceLock<Package> = OnceLock::new();
    PACKAGE.get_or_init(|| {
        let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("package-uri");
        let _ = std::fs::remove_dir_all(&out);
        build_package(&root().join("pkl"), &out);
        let server = serve_folder(&out);
        Package { out, server }
    })
}

/// #659: once a version is released, a branch that still names it must build: these tests serve the package from a folder, so what
/// github.com holds under that version is not what they test. 0.7.0 is published, and this tree differs from it.
#[test]
fn the_package_builds_at_a_version_that_is_already_published() {
    let work = temp_dir();
    let source = work.path().join("pkl");
    let copied = Command::new("cp")
        .arg("-R")
        .arg(root().join("pkl"))
        .arg(&source)
        .status();
    assert!(copied.is_ok_and(|s| s.success()), "the package is copied");
    let project = source.join("PklProject");
    let current = format!("version = \"{}\"", pkl_project_version());
    let text = std::fs::read_to_string(&project).unwrap();
    assert!(text.contains(&current), "PklProject names {current}");
    std::fs::write(&project, text.replace(&current, "version = \"0.7.0\"")).unwrap();

    build_package(&source, &work.path().join("out"));
}

fn uri() -> String {
    let v = pkl_project_version();
    format!(
        "package://github.com/pantheon-org/pantheon-scaffold/releases/download/v{v}/pantheon-scaffold@{v}#/Config.pkl"
    )
}

/// Renders a consumer file through the served package and returns the contract. A real consumer pins the package with the checksum of its
/// metadata file, which lands in the URI before the `#`.
fn render_through_package(consumer_body: &str, pin_checksum: bool) -> Value {
    let package = package();
    let work = temp_dir();
    let version = pkl_project_version();
    let metadata = std::fs::read(package.out.join(format!("pantheon-scaffold@{version}"))).unwrap();
    let sha: String = Sha256::digest(&metadata)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let uri = if pin_checksum {
        uri().replace("#/Config.pkl", &format!("::sha256:{sha}#/Config.pkl"))
    } else {
        uri()
    };
    // @@BUILTINS@@ in a consumer body is the package's own Builtins module, loaded from the same package URI.
    let body = consumer_body.replace(
        "@@BUILTINS@@",
        &uri.replace("#/Config.pkl", "#/Builtins.pkl"),
    );
    let consumer = work.path().join("consumer");
    std::fs::create_dir(&consumer).unwrap();
    let config = consumer.join("scaffold.pkl");
    std::fs::write(&config, format!("amends \"{uri}\"\n{body}\n")).unwrap();
    let output = Command::new("pkl")
        .args(["eval", "-f", "json", "--cache-dir"])
        .arg(work.path().join("cache"))
        .arg("--http-rewrite")
        .arg(format!(
            "https://github.com/=http://localhost:{}/",
            package.server.port
        ))
        .args(["--allowed-resources", "package:,https:,http:"])
        .arg(&config)
        .output()
        .expect("pkl runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("pkl prints JSON")
}

#[test]
fn a_package_loaded_from_a_package_uri_reports_that_uri_and_the_runner_reads_its_version_from_it() {
    let json = render_through_package(
        r#"options { ecosystem = "rust"; toolchain = "1.96.1" }"#,
        false,
    );
    assert_eq!(json["packageUri"], uri());
    assert_eq!(
        package_version_of(json["packageUri"].as_str()).unwrap(),
        Some(pkl_project_version())
    );
    assert_eq!(json["requires"], json!({ "runner": "0.0.0" }));
}

#[test]
fn the_ci_tools_the_builtins_declare_are_found_inside_the_package_zip() {
    let json = render_through_package(
        "import \"@@BUILTINS@@\"\noptions { ecosystem = \"typescript\"; reviewBot = \"pr-agent\" }\nfiles = Builtins.toolingFiles(options)",
        false,
    );
    let config = json["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == ".scaffold/mise/mise.toml")
        .expect("the CI mise config is rendered");
    let content = config["content"].as_str().unwrap();
    assert!(content.contains("\"npm:aislop\"") && content.contains("\"npm:ctxharness\""));
}

#[test]
fn a_package_loaded_from_a_local_folder_has_no_package_uri() {
    let json = eval(&fixture("minimal")).unwrap();
    assert!(json.get("packageUri").is_none());
    assert_eq!(json["requires"], json!({ "runner": "0.0.0" }));
}

#[test]
fn a_file_marked_remove_on_detach_reaches_the_contract_and_an_unmarked_one_does_not_carry_the_key()
{
    let json = render_through_package(
        "options { ecosystem = \"rust\"; toolchain = \"1.96.1\" }\nfiles { [\"up.txt\"] { content = \"x\\n\"; removeOnDetach = true }\n[\"b.txt\"] { content = \"y\\n\" } }",
        false,
    );
    let file = |path: &str| {
        json["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["path"] == path)
            .unwrap_or_else(|| panic!("no file {path}"))
    };
    assert_eq!(file("up.txt")["removeOnDetach"], true);
    assert!(file("b.txt").get("removeOnDetach").is_none());
}

#[test]
fn a_consumer_that_pins_the_package_with_its_checksum_still_gets_a_package_uri_the_runner_can_read_the_version_from()
 {
    let json = render_through_package(
        r#"options { ecosystem = "rust"; toolchain = "1.96.1" }"#,
        true,
    );
    let uri = json["packageUri"].as_str().unwrap();
    assert!(
        regex::Regex::new(r"::sha256:[0-9a-f]{64}#/Config\.pkl$")
            .unwrap()
            .is_match(uri),
        "{uri}"
    );
    assert_eq!(
        package_version_of(Some(uri)).unwrap(),
        Some(pkl_project_version())
    );
}

/// The runner pin in the rendered .mise.toml is the version of the package that rendered it, with no runnerVersion option set.
fn the_mise_builtin_pins_the_runner_at_the_package_version(pin_checksum: bool) {
    let json = render_through_package(
        "import \"@@BUILTINS@@\"\noptions { ecosystem = \"rust\"; toolchain = \"1.96.1\" }\nfiles { ...Builtins.miseFiles(options) }",
        pin_checksum,
    );
    let mise = json["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == ".mise.toml")
        .expect("a .mise.toml");
    let content = mise["content"].as_str().expect("a .mise.toml content");
    assert!(
        content.contains(&format!(
            "\"github:pantheon-org/pantheon-scaffold\" = \"{}\"",
            pkl_project_version()
        )),
        "{content}"
    );
    assert!(mise.get("template").is_none(), "{mise}");
    assert!(mise.get("context").is_none(), "{mise}");
}

#[test]
fn the_package_zip_leaves_out_every_builtins_tests_folder() {
    let package = package();
    let version = pkl_project_version();
    let zip = package.out.join(format!("pantheon-scaffold@{version}.zip"));
    let listing = Command::new("unzip")
        .arg("-Z1")
        .arg(&zip)
        .output()
        .expect("unzip runs");
    assert!(
        listing.status.success(),
        "{}",
        String::from_utf8_lossy(&listing.stderr)
    );
    let entries: Vec<String> = String::from_utf8_lossy(&listing.stdout)
        .lines()
        .map(str::to_owned)
        .collect();
    assert!(
        entries.iter().any(|e| e == "Builtins/pages/Builtin.pkl"),
        "{entries:?}"
    );
    let leaked: Vec<&str> = entries
        .iter()
        .filter(|e| e.split('/').any(|part| part == "tests"))
        .map(String::as_str)
        .collect();
    assert!(
        leaked.is_empty(),
        "the package zip carries test files: {leaked:?}"
    );
    let folders = std::fs::read_dir(root().join("pkl/Builtins"))
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().join("tests").is_dir())
        .count();
    assert!(folders > 0, "no Builtin has a tests folder");
}

#[test]
fn the_mise_builtin_pins_the_runner_at_the_package_version_when_loaded_from_a_package_uri() {
    the_mise_builtin_pins_the_runner_at_the_package_version(false);
}

#[test]
fn the_mise_builtin_pins_the_runner_at_the_package_version_when_loaded_from_a_package_uri_that_carries_the_pinned_checksum()
 {
    the_mise_builtin_pins_the_runner_at_the_package_version(true);
}
