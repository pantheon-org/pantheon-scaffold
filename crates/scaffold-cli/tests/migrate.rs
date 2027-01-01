//! `migrate` through the real binary, against a release: a local server in place of GitHub, and fake `gh` and `pkl` programs on
//! the PATH. The fake pkl prints a contract written by the test, with the address of the package the config amends, so these
//! tests are about what `migrate` reports and writes for a given contract, not about what the package renders; that is the
//! scenarios of features/migrate.feature, which use the real package.

use scaffold_core::workflow_path;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::process::Command;

mod common;
use common::program;

struct Setup {
    bin: tempfile::TempDir,
    repo: tempfile::TempDir,
    base: String,
}

struct Run {
    code: i32,
    out: String,
    err: String,
}

/// The contract the fake pkl prints. `files` is `(path, class, content)`; an external file has no content.
fn contract_json(files: &[(&str, &str, &str)]) -> String {
    let files: Vec<serde_json::Value> = files
        .iter()
        .map(|(path, class, content)| {
            let mut file = serde_json::json!({"path": path, "class": class, "mode": "0644"});
            if *class != "external" {
                file["content"] = serde_json::json!(content);
            }
            file
        })
        .collect();
    serde_json::json!({
        "schemaVersion": 4, "files": files, "pins": [],
        "escapeHatch": {"uses": 0, "constructs": 0}, "packageUri": "@URI@#/Config.pkl"
    })
    .to_string()
}

/// A server that knows release 0.2.0 (its checksums and an empty known-bad list), and fake `gh` and `pkl`.
fn setup(files: &[(&str, &str, &str)]) -> Setup {
    setup_with_presets(files, files)
}

/// The fake pkl prints `files` for a config that applies no Presets, and `with_presets` for one that lists some, as the real
/// package would once the Presets keep the files that drifted.
fn setup_with_presets(files: &[(&str, &str, &str)], with_presets: &[(&str, &str, &str)]) -> Setup {
    let bin = tempfile::tempdir().unwrap();
    program(&bin.path().join("gh"), "#!/bin/sh\nexit 0\n");
    std::fs::write(bin.path().join("contract.json"), contract_json(files)).unwrap();
    std::fs::write(
        bin.path().join("contract-presets.json"),
        contract_json(with_presets),
    )
    .unwrap();
    program(
        &bin.path().join("pkl"),
        &format!(
            "#!/bin/sh\nfor last; do :; done\nif [ -f \"{dir}/catalog.json\" ]; then case \"$*\" in *'renderValue(catalog)'*) cat \"{dir}/catalog.json\"; exit 0;; esac; fi\ncase \"$*\" in *scaffold.renovateConfig=renovate.json5*) echo \"the repository has the Renovate configuration renovate.json5\" >&2; exit 1;; esac\nuri=$(grep -o 'package://[^\"#]*' \"$last\" | head -1)\ncontract=\"{dir}/contract.json\"\nif grep -q '^presets {{' \"$last\"; then contract=\"{dir}/contract-presets.json\"; fi\nsed \"s|@URI@|$uri|\" \"$contract\"\n",
            dir = bin.path().display()
        ),
    );
    let routes: HashMap<String, String> = HashMap::from([
        ("/known-bad.json".to_owned(), "{\"versions\":[]}".to_owned()),
        (
            "/v0.2.0/checksums.txt".to_owned(),
            format!("{}  pantheon-scaffold@0.2.0\n", "c".repeat(64)),
        ),
    ]);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        while let Ok((mut stream, _)) = listener.accept() {
            let mut request = Vec::new();
            let mut buffer = [0u8; 1024];
            while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                match stream.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => request.extend_from_slice(&buffer[..n]),
                }
            }
            let text = String::from_utf8_lossy(&request);
            let path = text.split_whitespace().nth(1).unwrap_or("/").to_owned();
            let (status, body) = match routes.get(&path) {
                Some(body) => (200, body.clone()),
                None => (404, "gone".to_owned()),
            };
            let answer = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    Setup {
        bin,
        repo: tempfile::tempdir().unwrap(),
        base,
    }
}

impl Setup {
    fn put(&self, file: &str, text: &str) {
        let path = self.repo.path().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn run(&self, args: &[&str]) -> Run {
        let path = format!(
            "{}:{}",
            self.bin.path().display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let root = self.repo.path().display().to_string();
        let output = Command::new(env!("CARGO_BIN_EXE_pantheon-scaffold"))
            .arg("migrate")
            .args(["--root", &root, "--package-version", "0.2.0"])
            .args(args)
            .current_dir(self.repo.path())
            .env("PATH", path)
            .env("PANTHEON_SCAFFOLD_RELEASE_BASE", &self.base)
            .env(
                "PANTHEON_SCAFFOLD_KNOWN_BAD_URL",
                format!("{}/known-bad.json", self.base),
            )
            .env_remove("GITHUB_TOKEN")
            .env_remove("GH_TOKEN")
            .env_remove("CI")
            .output()
            .unwrap();
        Run {
            code: output.status.code().unwrap_or(-1),
            out: String::from_utf8_lossy(&output.stdout).trim().to_owned(),
            err: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        }
    }

    fn get(&self, file: &str) -> String {
        std::fs::read_to_string(self.repo.path().join(file)).unwrap()
    }

    fn exists(&self, file: &str) -> bool {
        self.repo.path().join(file).exists()
    }
}

const WORKFLOW: &str = "name: CI\n'on': push\njobs:\n  test:\n    timeout-minutes: 10\n";

/// A repository with one identical file, one YAML file equal to the render in other text, and one file of its own.
fn clean() -> Setup {
    let s = setup(&[
        ("a.toml", "owned", "x = 1\n"),
        (workflow_path!("ci.yml"), "owned", WORKFLOW),
        ("new.toml", "owned", "n = 1\n"),
    ]);
    s.put("a.toml", "x = 1\n");
    s.put(
        workflow_path!("ci.yml"),
        "# mine\nname: \"CI\"\n\"on\": push\njobs: {test: {timeout-minutes: 10}}\n",
    );
    s.put("README.md", "# mine\n");
    s
}

#[test]
fn a_dry_run_lists_every_file_with_its_class_and_writes_nothing() {
    let s = clean();
    let r = s.run(&["--toolchain", "1.96.1"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    for line in [
        "identical  a.toml",
        "identical  .github/workflows/ci.yml",
        "equal as YAML, different text: --write replaces it with the render's text",
        "new        new.toml",
        "per-repo   README.md",
        "migrate: 2 identical, 0 drifted, 1 new, 1 per-repo. Nothing was written. Run again with --write",
    ] {
        assert!(r.out.contains(line), "{line}\n{}", r.out);
    }
    assert!(!s.exists(".scaffold/config.pkl"));
    assert!(!s.exists("new.toml"));
    assert!(!s.exists(".scaffold/manifest.json"));
    assert!(s.get(workflow_path!("ci.yml")).starts_with("# mine"));
}

#[test]
fn a_dry_run_with_a_drifted_file_shows_the_difference_and_says_write_is_refused() {
    let s = clean();
    s.put("a.toml", "x = 2\n");
    let r = s.run(&["--toolchain", "1.96.1"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(r.out.contains("drifted    a.toml"), "{}", r.out);
    assert!(
        r.out
            .contains("yours has the line `x = 2`, which the scaffold's file does not"),
        "{}",
        r.out
    );
    assert!(
        r.out.contains(
            "migrate: 1 identical, 1 drifted, 1 new, 1 per-repo. Nothing was written. --write is refused while a drifted file has no choice; --keep <path> or --overwrite <path> chooses for one file, --as-presets keeps every unchosen one as a Preset and --accept-builtins replaces every unchosen one with the Builtins' file."
        ),
        "{}",
        r.out
    );
    assert!(!s.exists(".scaffold/config.pkl") && !s.exists("new.toml"));
}

#[test]
fn write_is_refused_while_a_file_has_drifted_and_nothing_is_written() {
    let s = clean();
    s.put("a.toml", "x = 2\n");
    let r = s.run(&["--toolchain", "1.96.1", "--write"]);
    assert_eq!(r.code, 3, "{} {}", r.out, r.err);
    assert!(
        r.err.contains("1 drifted file(s) have no choice") && r.err.contains("  a.toml"),
        "{}",
        r.err
    );
    assert_eq!(s.get("a.toml"), "x = 2\n");
    assert!(
        !s.exists(".scaffold/config.pkl")
            && !s.exists("new.toml")
            && !s.exists(".scaffold/manifest.json")
    );
}

#[test]
fn write_creates_the_new_files_and_adopts_the_yaml_text_and_leaves_the_repositorys_own_files() {
    let s = clean();
    let r = s.run(&["--toolchain", "1.96.1", "--write"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(
        r.out.contains(
            "Wrote .scaffold/config.pkl and 2 file(s). Next: run mise lock, then commit."
        ),
        "{}",
        r.out
    );
    assert_eq!(s.get("new.toml"), "n = 1\n");
    assert_eq!(s.get(workflow_path!("ci.yml")), WORKFLOW);
    assert_eq!(s.get("README.md"), "# mine\n");
    assert!(
        s.get(".scaffold/config.pkl")
            .contains("v0.2.0/pantheon-scaffold@0.2.0")
    );
    assert!(
        s.get(".scaffold/manifest.json")
            .contains("\"packageVersion\": \"0.2.0\"")
    );
}

#[test]
fn a_render_that_would_be_refused_for_another_reason_stops_before_anything_is_written() {
    // A manifest from an earlier render lists a file the config no longer renders, with another hash than the file has: the
    // render refuses to delete a file edited by hand since then, which the classification alone does not see.
    let s = setup(&[
        ("a.toml", "owned", "x = 1\n"),
        ("new.toml", "owned", "n = 1\n"),
    ]);
    s.put("a.toml", "x = 1\n");
    s.put("gone.toml", "g = 1\n");
    s.put(
        ".scaffold/manifest.json",
        &format!(
            "{{\n  \"manifestVersion\": 1,\n  \"files\": {{\n    \"gone.toml\": {{\n      \"class\": \"owned\",\n      \"hash\": \"{}\"\n    }}\n  }}\n}}\n",
            "0".repeat(64)
        ),
    );
    for args in [
        &["--toolchain", "1.96.1"][..],
        &["--toolchain", "1.96.1", "--write"][..],
    ] {
        let r = s.run(args);
        assert_eq!(r.code, 3, "{} {}", r.out, r.err);
        assert!(
            r.err
                .contains("gone.toml: no longer rendered, but it was edited by hand"),
            "{}",
            r.err
        );
        assert!(!s.exists(".scaffold/config.pkl") && !s.exists("new.toml"));
    }
}

#[test]
fn an_existing_scaffold_pkl_is_refused_and_left_alone() {
    let s = clean();
    s.put("scaffold.pkl", "mine\n");
    let r = s.run(&["--toolchain", "1.96.1", "--write"]);
    assert_eq!(r.code, 3, "{} {}", r.out, r.err);
    assert!(r.err.contains("scaffold.pkl already exists"), "{}", r.err);
    assert!(r.err.contains("migrate writes it once"), "{}", r.err);
    assert_eq!(s.get("scaffold.pkl"), "mine\n");
}

#[test]
fn a_missing_toolchain_is_a_usage_error_that_names_migrate() {
    let s = clean();
    let r = s.run(&["--ecosystem", "rust"]);
    assert_eq!(r.code, 2, "{} {}", r.out, r.err);
    assert!(
        r.err.contains(
            "migrate needs --toolchain with --ecosystem rust, for example --toolchain 1.96.1"
        ),
        "{}",
        r.err
    );
}

#[test]
fn a_seed_that_exists_and_an_external_file_are_named_and_not_counted() {
    let s = setup(&[
        ("SECURITY.md", "seed", "theirs\n"),
        (workflow_path!("release.yml"), "external", ""),
    ]);
    s.put("SECURITY.md", "mine\n");
    let r = s.run(&["--toolchain", "1.96.1"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(r.out.contains("seed-kept  SECURITY.md"), "{}", r.out);
    assert!(
        r.out.contains("external   .github/workflows/release.yml"),
        "{}",
        r.out
    );
    assert!(
        r.out
            .contains("migrate: 0 identical, 0 drifted, 0 new, 0 per-repo."),
        "{}",
        r.out
    );
}

/// A repository with one drifted file `a.toml`, and a contract that, once the Preset keeps the file, renders the file as it is.
fn drifted() -> Setup {
    let s = setup_with_presets(
        &[
            ("a.toml", "owned", "x = 1\n"),
            ("new.toml", "owned", "n = 1\n"),
        ],
        &[
            ("a.toml", "owned", "x = 2\n"),
            ("new.toml", "owned", "n = 1\n"),
        ],
    );
    s.put("a.toml", "x = 2\n");
    s.put("README.md", "# mine\n");
    s
}

#[test]
fn as_presets_in_a_dry_run_lists_the_preset_and_writes_nothing() {
    let s = drifted();
    let r = s.run(&["--toolchain", "1.96.1", "--as-presets"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(
        r.out.contains("preset     presets/a.pkl  keeps a.toml"),
        "{}",
        r.out
    );
    assert!(
        r.out.contains("migrate: 0 identical, 1 drifted, 1 new, 1 per-repo. Nothing was written. Run again with --write to write scaffold.pkl, 1 Preset(s) and the new files."),
        "{}",
        r.out
    );
    assert!(
        !s.exists(".scaffold/presets/a.pkl")
            && !s.exists(".scaffold/config.pkl")
            && !s.exists("new.toml")
    );
}

const FEED_BACK: &str = "           an addition other repositories would want belongs in pantheon-scaffold: file an issue (migrate-repository skill, \"Findings to feed back\")";

#[test]
fn a_kept_preset_lists_what_it_adds_beyond_the_scaffold() {
    let s = drifted();
    let r = s.run(&["--toolchain", "1.96.1", "--as-presets"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    let expected = format!(
        "preset     presets/a.pkl  keeps a.toml\n           adds beyond the scaffold's file:\n             - the line `x = 2`\n{FEED_BACK}\n"
    );
    assert!(r.out.contains(&expected), "{}", r.out);
}

#[test]
fn a_kept_preset_that_adds_nothing_says_so() {
    let s = setup_with_presets(
        &[("a.toml", "owned", "x = 1\ny = 2\n")],
        &[("a.toml", "owned", "x = 1\n")],
    );
    s.put("a.toml", "x = 1\n");
    let r = s.run(&["--toolchain", "1.96.1", "--keep", "a.toml"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(
        r.out.contains("preset     presets/a.pkl  keeps a.toml\n           adds nothing beyond the scaffold's file: --overwrite a.toml would lose nothing of yours\n"),
        "{}",
        r.out
    );
    assert!(!r.out.contains(FEED_BACK), "{}", r.out);
}

/// A synthetic pair shaped like the `.plumber.yaml` and `.gitignore` a TypeScript consumer kept on migration (#337, #543).
const PLUMBER_RENDERED: &str = "# Plumber configuration\nversion: \"2.0\"\ngithub:\n  controls:\n    pipelineMustNotLeakSecretsInConfig:\n      enabled: false\n    githubActionMustComeFromAuthorizedSources:\n      enabled: true\n      trustedGithubActions:\n        - getplumber/plumber\n        - jdx/mise-action\n    branchMustBeProtected:\n      enabled: false\n";
const PLUMBER_KEPT: &str = "# Plumber Configuration, our own\nversion: \"2.0\"\ngithub:\n  controls:\n    githubActionMustComeFromAuthorizedSources:\n      enabled: true\n      trustedGithubActions:\n        - jdx/mise-action\n        - getplumber/plumber\n    containerImageMustNotUseForbiddenTags:\n      enabled: true\n      tags: [latest, dev, development, staging, main, master]\n      containerImagesMustBePinnedByDigest: false\n    pipelineMustNotUseDockerInDocker:\n      enabled: true\n      detectInsecureDaemon: true\n    branchMustBeProtected:\n      enabled: false\n      defaultMustBeProtected: true\n      namePatterns: [main, master]\n";
const GITIGNORE_RENDERED: &str = "node_modules/\ndist/\ncoverage/\n.context/\n";
const GITIGNORE_KEPT: &str = "node_modules/\nbun.lock\ndist/\n.env\n# local hooks\nhk.local.pkl\n";

#[test]
fn kept_plumber_and_gitignore_presets_name_the_policies_and_lines_they_add() {
    let s = setup_with_presets(
        &[
            (".plumber.yaml", "owned", PLUMBER_RENDERED),
            (".gitignore", "owned", GITIGNORE_RENDERED),
        ],
        &[
            (".plumber.yaml", "owned", PLUMBER_KEPT),
            (".gitignore", "owned", GITIGNORE_KEPT),
        ],
    );
    s.put(".plumber.yaml", PLUMBER_KEPT);
    s.put(".gitignore", GITIGNORE_KEPT);
    let r = s.run(&[
        "--toolchain",
        "1.96.1",
        "--keep",
        ".plumber.yaml",
        "--keep",
        ".gitignore",
    ]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    let plumber = format!(
        "preset     presets/plumber.pkl  keeps .plumber.yaml\n           adds beyond the scaffold's file:\n\
         \x20            - `github.controls.branchMustBeProtected.defaultMustBeProtected` = true (inert: enabled is false)\n\
         \x20            - `github.controls.branchMustBeProtected.namePatterns` = \"main\", \"master\" (inert: enabled is false)\n\
         \x20            - `github.controls.containerImageMustNotUseForbiddenTags` = enabled, tags (6 items), containerImagesMustBePinnedByDigest\n\
         \x20            - `github.controls.pipelineMustNotUseDockerInDocker` = enabled, detectInsecureDaemon\n{FEED_BACK}\n"
    );
    assert!(r.out.contains(&plumber), "{}", r.out);
    let gitignore = format!(
        "preset     presets/gitignore.pkl  keeps .gitignore\n           adds beyond the scaffold's file:\n\
         \x20            - the line `bun.lock`\n\
         \x20            - the line `.env`\n\
         \x20            - the line `hk.local.pkl`\n{FEED_BACK}\n"
    );
    assert!(r.out.contains(&gitignore), "{}", r.out);
}

#[test]
fn as_presets_with_write_keeps_the_file_in_a_preset_and_records_it() {
    let s = drifted();
    let r = s.run(&["--toolchain", "1.96.1", "--write", "--as-presets"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(
        r.out.contains(
            "Wrote .scaffold/config.pkl, 1 Preset(s) and 1 file(s). Next: run mise lock, then commit."
        ),
        "{}",
        r.out
    );
    assert_eq!(s.get("a.toml"), "x = 2\n");
    assert_eq!(s.get("new.toml"), "n = 1\n");
    let preset = s.get(".scaffold/presets/a.pkl");
    assert!(
        preset.contains("content = #\"\"\"\nx = 2\n\n\"\"\"#"),
        "{preset}"
    );
    let config = s.get(".scaffold/config.pkl");
    assert!(
        config.contains("presets {\n  \"presets/a.pkl\"\n}"),
        "{config}"
    );
    assert!(
        config.contains("files = preset0.apply(standard)"),
        "{config}"
    );
    let manifest = s.get(".scaffold/manifest.json");
    assert!(
        manifest.contains("\"presets\": {\n    \"presets/a.pkl\": \""),
        "{manifest}"
    );
    assert!(
        manifest.contains("\"packageVersion\": \"0.2.0\""),
        "{manifest}"
    );
}

#[test]
fn when_the_presets_do_not_reproduce_a_file_nothing_is_written() {
    // The contract with Presets still renders `x = 3`, so the Preset has not kept the file.
    let s = setup_with_presets(
        &[("a.toml", "owned", "x = 1\n")],
        &[("a.toml", "owned", "x = 3\n")],
    );
    s.put("a.toml", "x = 2\n");
    let r = s.run(&["--toolchain", "1.96.1", "--write", "--as-presets"]);
    assert_eq!(r.code, 1, "{} {}", r.out, r.err);
    assert!(
        r.err
            .contains("the Presets do not reproduce 1 file(s), so nothing was written:\n  a.toml"),
        "{}",
        r.err
    );
    assert!(!s.exists(".scaffold/presets/a.pkl") && !s.exists(".scaffold/config.pkl"));
    assert_eq!(s.get("a.toml"), "x = 2\n");
}

#[test]
fn a_drifted_file_that_is_not_text_stops_the_run_and_writes_nothing() {
    let s = setup(&[("a.bin", "owned", "x\n")]);
    std::fs::write(s.repo.path().join("a.bin"), [0xff, 0xfe]).unwrap();
    let r = s.run(&["--toolchain", "1.96.1", "--write", "--as-presets"]);
    assert_eq!(r.code, 1, "{} {}", r.out, r.err);
    assert!(
        r.err.contains("a.bin cannot be kept as a Preset"),
        "{}",
        r.err
    );
    assert!(!s.exists(".scaffold/config.pkl") && !s.exists("presets"));
}

#[test]
fn a_preset_does_not_take_the_name_of_a_file_already_under_presets() {
    let s = drifted();
    s.put(".scaffold/presets/a.pkl", "mine\n");
    let r = s.run(&["--toolchain", "1.96.1", "--write", "--as-presets"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert_eq!(s.get(".scaffold/presets/a.pkl"), "mine\n");
    assert!(s.exists(".scaffold/presets/a-2.pkl"));
    assert!(
        s.get(".scaffold/config.pkl")
            .contains("\"presets/a-2.pkl\"")
    );
}

#[test]
fn a_refusal_found_by_the_plan_stops_the_run_before_any_preset_is_written() {
    // The manifest records another hash for a file no longer rendered than the file has: the render refuses to delete it.
    let s = drifted();
    s.put("gone.toml", "g = 1\n");
    s.put(
        ".scaffold/manifest.json",
        &format!(
            "{{\n  \"manifestVersion\": 1,\n  \"files\": {{\n    \"gone.toml\": {{\n      \"class\": \"owned\",\n      \"hash\": \"{}\"\n    }}\n  }}\n}}\n",
            "0".repeat(64)
        ),
    );
    let r = s.run(&["--toolchain", "1.96.1", "--write", "--as-presets"]);
    assert_eq!(r.code, 3, "{} {}", r.out, r.err);
    assert!(
        r.err
            .contains("gone.toml: no longer rendered, but it was edited by hand"),
        "{}",
        r.err
    );
    assert!(!s.exists(".scaffold/presets/a.pkl") && !s.exists(".scaffold/config.pkl"));
}

impl Setup {
    /// Makes the repository a git work tree with everything committed.
    fn commit_all(&self) {
        let root = self.repo.path().display().to_string();
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["add", "-A"],
            &["commit", "-q", "-m", "snapshot"],
        ] {
            let mut command = Command::new("git");
            command
                .args([
                    "-C",
                    &root,
                    "-c",
                    "user.name=tests",
                    "-c",
                    "user.email=tests@example.invalid",
                ])
                .args(["-c", "commit.gpgsign=false"])
                .args(args);
            for (key, _) in std::env::vars_os() {
                if key.to_string_lossy().starts_with("GIT_") {
                    command.env_remove(key);
                }
            }
            let out = command.output().expect("git runs");
            assert!(
                out.status.success(),
                "git {args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }
}

#[test]
fn keep_with_write_keeps_the_named_file_as_a_preset_and_replaces_nothing() {
    let s = drifted();
    let r = s.run(&["--toolchain", "1.96.1", "--keep", "a.toml", "--write"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(r.out.contains("1 Preset(s)"), "{}", r.out);
    assert!(s.exists(".scaffold/presets/a.pkl"));
    assert_eq!(s.get("a.toml"), "x = 2\n");
    assert!(!r.out.contains("replaces nothing"), "{}", r.out);
    assert!(
        !r.out.contains("replaced by --accept-builtins"),
        "{}",
        r.out
    );
}

#[test]
fn overwrite_with_write_replaces_the_named_file_and_writes_no_preset() {
    let s = drifted();
    s.commit_all();
    let r = s.run(&["--toolchain", "1.96.1", "--overwrite", "a.toml", "--write"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert_eq!(s.get("a.toml"), "x = 1\n");
    assert!(!s.exists("presets"), "no Preset for a replaced file");
    assert!(!r.out.contains("Preset(s)"), "{}", r.out);
    assert!(r.out.ends_with("replaced by --accept-builtins (the git diff of the adoption commit is the full record):\n  a.toml"), "{}", r.out);
}

#[test]
fn a_choice_for_a_file_that_has_not_drifted_is_a_usage_error_and_writes_nothing() {
    let s = drifted();
    let r = s.run(&["--toolchain", "1.96.1", "--keep", "new.toml", "--write"]);
    assert_eq!(r.code, 2, "{} {}", r.out, r.err);
    assert!(
        r.err.contains("--keep new.toml: that file has not drifted"),
        "{}",
        r.err
    );
    assert!(!s.exists(".scaffold/config.pkl"));
}

#[test]
fn accept_builtins_in_a_dry_run_reports_the_git_check_and_what_it_would_replace_and_writes_nothing()
{
    let s = drifted();
    s.commit_all();
    let r = s.run(&["--toolchain", "1.96.1", "--accept-builtins"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    for line in [
        "drifted    a.toml",
        "git guard: ok, 1 file(s) to replace are tracked and the tree is clean",
        "would replace 1 file(s)",
        "Nothing was written.",
    ] {
        assert!(r.out.contains(line), "{line}\n{}", r.out);
    }
    assert!(
        !r.out.contains("replaced by --accept-builtins"),
        "{}",
        r.out
    );
    assert_eq!(s.get("a.toml"), "x = 2\n");
    assert!(!s.exists(".scaffold/config.pkl") && !s.exists("new.toml"));
}

#[test]
fn accept_builtins_in_a_dry_run_outside_git_says_a_write_would_be_refused() {
    let s = drifted();
    let r = s.run(&["--toolchain", "1.96.1", "--accept-builtins"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(
        r.out.contains("git guard: a write would be refused:\n  not a git repository: files cannot be replaced without git"),
        "{}",
        r.out
    );
    assert!(r.out.contains("would replace 1 file(s)"), "{}", r.out);
    assert!(!r.out.contains("git guard: ok"), "{}", r.out);
    assert_eq!(s.get("a.toml"), "x = 2\n");
}

#[test]
fn accept_builtins_with_write_replaces_the_drifted_file_and_names_it_last() {
    let s = drifted();
    s.commit_all();
    let r = s.run(&["--toolchain", "1.96.1", "--accept-builtins", "--write"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert_eq!(s.get("a.toml"), "x = 1\n");
    assert!(
        s.exists(".scaffold/config.pkl")
            && s.exists("new.toml")
            && s.exists(".scaffold/manifest.json")
    );
    assert!(
        r.out.ends_with("replaced by --accept-builtins (the git diff of the adoption commit is the full record):\n  a.toml"),
        "{}",
        r.out
    );
    assert!(!r.out.contains("would replace"), "{}", r.out);
    assert_eq!(
        s.get("README.md"),
        "# mine\n",
        "the repository's own files are left alone"
    );
}

#[test]
fn accept_builtins_with_write_is_refused_while_a_tracked_file_has_uncommitted_changes() {
    let s = drifted();
    s.commit_all();
    s.put("README.md", "# edited\n");
    let r = s.run(&["--toolchain", "1.96.1", "--accept-builtins", "--write"]);
    assert_eq!(r.code, 3, "{} {}", r.out, r.err);
    assert!(
        r.err.contains("refused: --accept-builtins needs git to hold what it replaces, nothing was written:\n  the tracked tree is not clean"),
        "{}",
        r.err
    );
    assert_eq!(s.get("a.toml"), "x = 2\n");
    assert!(!s.exists(".scaffold/config.pkl") && !s.exists("new.toml"));
    assert!(
        !r.out.contains("replaced by --accept-builtins"),
        "{}",
        r.out
    );
}

#[test]
fn accept_builtins_with_write_is_refused_outside_git() {
    let s = drifted();
    let r = s.run(&["--toolchain", "1.96.1", "--accept-builtins", "--write"]);
    assert_eq!(r.code, 3, "{} {}", r.out, r.err);
    assert!(r.err.contains("not a git repository"), "{}", r.err);
    assert_eq!(s.get("a.toml"), "x = 2\n");
    assert!(!s.exists(".scaffold/config.pkl"));
}

#[test]
fn accept_builtins_with_nothing_drifted_replaces_nothing() {
    let s = clean();
    let r = s.run(&["--toolchain", "1.96.1", "--accept-builtins"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(
        r.out
            .contains("no file has drifted, so --accept-builtins replaces nothing"),
        "{}",
        r.out
    );
    assert!(!r.out.contains("git guard"), "{}", r.out);
}

#[test]
fn accept_builtins_cannot_be_combined_with_as_presets_and_is_refused_before_anything_is_evaluated()
{
    let s = drifted();
    let r = s.run(&["--toolchain", "1.96.1", "--accept-builtins", "--as-presets"]);
    assert_eq!(r.code, 2, "{} {}", r.out, r.err);
    assert!(
        r.err
            .contains("--accept-builtins cannot be used with --as-presets"),
        "{}",
        r.err
    );
    assert!(r.out.is_empty(), "{}", r.out);
}

#[test]
fn the_release_history_is_reported_and_written_as_the_seed_options() {
    let s = setup(&[("a.toml", "owned", "x = 1\n")]);
    s.put("a.toml", "x = 1\n");
    s.put("package.json", "{\"version\": \"2.0.1\"}\n");
    s.put(
        workflow_path!("release.yml"),
        "jobs:\n  r:\n    steps:\n      - uses: googleapis/release-please-action@v4\n        with:\n          release-type: node\n",
    );
    let r = s.run(&["--toolchain", "1.96.1", "--write"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(
        r.out.contains(
            "release    .github/release-please-manifest.json starts at 2.0.1: there is no release tag, and package.json holds 2.0.1"
        ),
        "{}",
        r.out
    );
    assert!(
        r.out.contains("release    .github/release-please-config.json gets release-type node: it is set in .github/workflows/release.yml"),
        "{}",
        r.out
    );
    let config = s.get(".scaffold/config.pkl");
    assert!(
        config.contains("  seedReleaseVersion = \"2.0.1\"\n  seedReleaseType = \"node\"\n"),
        "{config}"
    );
}

#[test]
fn the_release_warnings_follow_the_file_report_and_name_the_fix() {
    let s = setup(&[("a.toml", "owned", "x = 1\n")]);
    s.put("a.toml", "x = 1\n");
    s.put("Cargo.toml", "[workspace.package]\nversion = \"1.0.0\"\n");
    s.put("changelog.d/one.md", "a\n");
    let r = s.run(&["--toolchain", "1.96.1"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    let file = r.out.find("identical  a.toml").expect("the file report");
    let cargo = r
        .out
        .find("warning    .github/release-please-config.json gets release-type simple, which does not bump the version in Cargo.toml [workspace.package]. Fix: after --write, add")
        .unwrap_or_else(|| panic!("{}", r.out));
    let fragments = r
        .out
        .find("warning    changelog.d/ holds changelog fragments")
        .unwrap_or_else(|| panic!("{}", r.out));
    assert!(file < cargo && cargo < fragments, "{}", r.out);
}

#[test]
fn a_history_without_conventional_commits_is_a_warning_under_the_file_report() {
    let s = setup(&[(
        workflow_path!("pr-conventional-commits.yml"),
        "owned",
        "x: 1\n",
    )]);
    s.put("README.md", "r\n");
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["add", "-A"],
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "-q",
            "-m",
            "New pack",
        ],
    ] {
        git_out(&s, args);
    }
    let r = s.run(&["--toolchain", "1.96.1"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    let file = r
        .out
        .find("new        .github/workflows/pr-conventional-commits.yml");
    let warning = r
        .out
        .find("warning    0 of the last 1 commit subjects start with a conventional commit type");
    assert!(file.is_some() && file < warning, "{}", r.out);
}

#[test]
fn features_all_is_written_to_the_config_by_migrate_and_default_writes_nothing() {
    let s = setup(&[("a.toml", "owned", "x = 1\n")]);
    s.put("a.toml", "x = 1\n");
    let r = s.run(&["--toolchain", "1.96.1", "--features", "all", "--write"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(
        s.get(".scaffold/config.pkl")
            .contains("  features = \"all\"\n}\n"),
        "{}",
        s.get(".scaffold/config.pkl")
    );

    let d = setup(&[("a.toml", "owned", "x = 1\n")]);
    d.put("a.toml", "x = 1\n");
    let r = d.run(&[
        "--toolchain",
        "1.96.1",
        "--features",
        "all",
        "--features",
        "default",
        "--write",
    ]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(
        !d.get(".scaffold/config.pkl").contains("features"),
        "{}",
        d.get(".scaffold/config.pkl")
    );
}

#[test]
fn features_all_is_written_to_the_config_when_the_drifted_files_are_kept_as_presets() {
    let s = drifted();
    let r = s.run(&[
        "--toolchain",
        "1.96.1",
        "--features",
        "all",
        "--write",
        "--as-presets",
    ]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    let config = s.get(".scaffold/config.pkl");
    assert!(config.contains("  features = \"all\"\n}\n"), "{config}");
    assert!(config.contains("presets {"), "{config}");
}

#[test]
fn features_with_a_value_other_than_default_or_all_is_a_usage_error_and_writes_nothing() {
    let s = drifted();
    let r = s.run(&["--toolchain", "1.96.1", "--features", "foo,bar", "--write"]);
    assert_eq!(r.code, 2, "{} {}", r.out, r.err);
    assert!(
        r.err.contains("--features must be default or all"),
        "{}",
        r.err
    );
    assert!(
        r.out.is_empty() && !s.exists(".scaffold/config.pkl"),
        "{}",
        r.out
    );
}

const OLD_RENOVATE: &str = "{\n  timezone: 'Europe/London',\n}\n";
const RENDERED_RENOVATE: &str = "{\n}\n";
const MOVED_RENOVATE: &str = "{\n  timezone: 'Europe/London',\n}\n";

/// A repository with a root `renovate.json5`, which the real Renovate Builtin refuses to render beside (the fake pkl does the
/// same when it is not told the file is the rendered one). The contract with the Preset applied holds the old file's setting.
fn renovate() -> Setup {
    let s = setup_with_presets(
        &[
            ("new.toml", "owned", "n = 1\n"),
            (".github/renovate.json5", "owned", RENDERED_RENOVATE),
        ],
        &[
            ("new.toml", "owned", "n = 1\n"),
            (".github/renovate.json5", "owned", MOVED_RENOVATE),
        ],
    );
    s.put("renovate.json5", OLD_RENOVATE);
    s
}

#[test]
fn a_root_renovate_file_is_reported_as_a_move_and_the_dry_run_writes_nothing() {
    let s = renovate();
    let r = s.run(&["--toolchain", "1.96.1"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    for line in [
        "move       renovate.json5  Renovate reads it before .github/renovate.json5",
        "presets/renovate.pkl adds its rules to .github/renovate.json5 and --write deletes it",
        "           carried: timezone",
        "0 identical, 0 drifted, 2 new, 0 per-repo. Nothing was written. Run again with --write to write scaffold.pkl, 1 Preset(s) and the new files.",
    ] {
        assert!(r.out.contains(line), "{line}\n{}", r.out);
    }
    assert!(!r.out.contains("keeps .github/renovate.json5"), "{}", r.out);
    assert!(!r.out.contains("per-repo   renovate.json5"), "{}", r.out);
    assert_eq!(s.get("renovate.json5"), OLD_RENOVATE);
    assert!(!s.exists(".scaffold/presets/renovate.pkl") && !s.exists(".scaffold/config.pkl"));
}

#[test]
fn write_keeps_the_rules_in_a_preset_and_then_deletes_the_old_file() {
    let s = renovate();
    let r = s.run(&["--toolchain", "1.96.1", "--write"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(
        r.out
            .contains("deleted renovate.json5: its rules are in presets/renovate.pkl"),
        "{}",
        r.out
    );
    assert!(!s.exists("renovate.json5"));
    assert!(
        s.get(".scaffold/presets/renovate.pkl")
            .contains("timezone: 'Europe/London',")
    );
    assert_eq!(s.get(".github/renovate.json5"), MOVED_RENOVATE);
    assert!(
        s.get(".scaffold/config.pkl")
            .contains("\"presets/renovate.pkl\"")
    );
}

#[test]
fn the_renovate_preset_never_takes_the_name_of_a_file_already_under_presets() {
    let s = renovate();
    s.put(".scaffold/presets/renovate.pkl", "mine\n");
    let r = s.run(&["--toolchain", "1.96.1", "--write"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert_eq!(s.get(".scaffold/presets/renovate.pkl"), "mine\n");
    assert!(s.exists(".scaffold/presets/renovate-2.pkl"));
    assert!(
        s.get(".scaffold/config.pkl")
            .contains("presets/renovate-2.pkl")
    );
}

#[test]
fn the_renovate_preset_never_takes_the_name_of_a_preset_for_a_drifted_file() {
    let s = setup_with_presets(
        &[
            ("renovate.toml", "owned", "x = 1\n"),
            (".github/renovate.json5", "owned", RENDERED_RENOVATE),
        ],
        &[
            ("renovate.toml", "owned", "x = 2\n"),
            (".github/renovate.json5", "owned", MOVED_RENOVATE),
        ],
    );
    s.put("renovate.toml", "x = 2\n");
    s.put("renovate.json5", OLD_RENOVATE);
    let r = s.run(&["--toolchain", "1.96.1", "--write", "--as-presets"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(
        r.out
            .contains("preset     presets/renovate.pkl  keeps renovate.toml"),
        "{}",
        r.out
    );
    assert!(s.get(".scaffold/presets/renovate.pkl").contains("x = 2"));
    assert!(
        s.get(".scaffold/presets/renovate-2.pkl")
            .contains("timezone")
    );
}

#[test]
fn a_root_renovate_file_with_nowhere_to_go_stops_the_run_and_writes_nothing() {
    let s = setup(&[("new.toml", "owned", "n = 1\n")]);
    s.put("renovate.json5", OLD_RENOVATE);
    let r = s.run(&["--toolchain", "1.96.1", "--write"]);
    assert_eq!(r.code, 1, "{} {}", r.out, r.err);
    assert!(
        r.err.contains(".github/renovate.json5 is not rendered"),
        "{}",
        r.err
    );
    assert!(
        s.exists("renovate.json5") && !s.exists(".scaffold/config.pkl") && !s.exists("presets")
    );
}

#[test]
fn a_skill_the_repository_ships_turns_skills_on_and_names_it_in_the_written_config() {
    let s = clean();
    s.put(
        "skills/personality/SKILL.md",
        "---\nname: personality\n---\n",
    );
    s.put(".agents/skills/dev/SKILL.md", "---\nname: dev\n---\n");
    let r = s.run(&["--toolchain", "1.96.1", "--write"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(
        r.out.contains(
            "skill      skills/personality/SKILL.md: skills = true, skillName = \"personality\""
        ),
        "{}",
        r.out
    );
    assert!(r.out.contains("below B"), "{}", r.out);
    assert!(
        r.out.contains(
            "skill      .agents/skills/dev/SKILL.md: a development skill, reported and not audited"
        ),
        "{}",
        r.out
    );
    let config = s.get(".scaffold/config.pkl");
    assert!(
        config.contains("  skills = true\n  skillName = \"personality\"\n"),
        "{config}"
    );
    assert!(!config.contains("\"dev\""), "{config}");
}

#[test]
fn a_development_skill_alone_leaves_skills_off() {
    let s = clean();
    s.put(".agents/skills/dev/SKILL.md", "---\nname: dev\n---\n");
    let r = s.run(&["--toolchain", "1.96.1", "--write"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    let config = s.get(".scaffold/config.pkl");
    assert!(
        config.contains("  skills = false\n") && !config.contains("skillName"),
        "{config}"
    );
}

#[test]
fn several_skills_are_a_usage_error_that_asks_which_one_and_writes_nothing() {
    let s = clean();
    s.put("skills/a/SKILL.md", "x\n");
    s.put("skills/b/SKILL.md", "x\n");
    let r = s.run(&["--toolchain", "1.96.1", "--write"]);
    assert_eq!(r.code, 2, "{} {}", r.out, r.err);
    assert!(
        r.err.contains("found 2 skills under skills/: a, b")
            && r.err.contains("--skills --skill-name <name>"),
        "{}",
        r.err
    );
    assert!(!s.exists(".scaffold/config.pkl"));
    let chosen = s.run(&[
        "--toolchain",
        "1.96.1",
        "--skills",
        "--skill-name",
        "b",
        "--write",
    ]);
    assert_eq!(chosen.code, 0, "{} {}", chosen.out, chosen.err);
    assert!(s.get(".scaffold/config.pkl").contains("skillName = \"b\""));
}

const OLD_PLUMBER: &str = "jobs:\n  gate:\n    steps:\n      - run: bash .github/workflows/scripts/plumber-gate.sh\n      - run: bash .github/workflows/scripts/plumber-file-issues.sh\n      - run: bash .github/workflows/scripts/plumber-pr-comment.sh\n";
const NEW_PLUMBER: &str =
    "jobs:\n  gate:\n    steps:\n      - run: bash .github/scripts/plumber-gate.sh\n";
const PLUMBER_SCRIPTS: [&str; 3] = [
    ".github/workflows/scripts/plumber-gate.sh",
    ".github/workflows/scripts/plumber-file-issues.sh",
    ".github/workflows/scripts/plumber-pr-comment.sh",
];

/// A repository whose plumber.yml ran three scripts that the scaffold's plumber.yml does not.
fn replaced_workflow() -> Setup {
    let s = setup_with_presets(
        &[(workflow_path!("scan-plumber.yml"), "owned", NEW_PLUMBER)],
        &[(workflow_path!("scan-plumber.yml"), "owned", OLD_PLUMBER)],
    );
    s.put(workflow_path!("scan-plumber.yml"), OLD_PLUMBER);
    for script in PLUMBER_SCRIPTS {
        s.put(script, "echo\n");
    }
    s
}

#[test]
fn the_scripts_a_replaced_workflow_ran_are_reported_as_orphaned_by_name() {
    let s = replaced_workflow();
    let r = s.run(&["--toolchain", "1.96.1", "--accept-builtins"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    for script in PLUMBER_SCRIPTS {
        let line = format!(
            "orphaned   {script}: named by .github/workflows/scan-plumber.yml, which the scaffold's file replaces, and by nothing that stays"
        );
        assert!(r.out.contains(&line), "{line}\n{}", r.out);
    }
    assert!(
        r.out.contains(
            "--remove-orphans with --write deletes the 3 orphaned file(s); git must hold them"
        ),
        "{}",
        r.out
    );
    for script in PLUMBER_SCRIPTS {
        assert!(s.exists(script), "{script}");
    }
}

#[test]
fn a_kept_workflow_leaves_no_orphan() {
    let s = replaced_workflow();
    let r = s.run(&[
        "--toolchain",
        "1.96.1",
        "--keep",
        workflow_path!("scan-plumber.yml"),
    ]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(!r.out.contains("orphaned"), "{}", r.out);
}

#[test]
fn remove_orphans_with_write_deletes_them_and_says_so_and_without_it_they_stay() {
    let s = replaced_workflow();
    s.commit_all();
    let r = s.run(&["--toolchain", "1.96.1", "--accept-builtins", "--write"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    for script in PLUMBER_SCRIPTS {
        assert!(s.exists(script), "kept without --remove-orphans: {script}");
    }

    let s = replaced_workflow();
    s.commit_all();
    let r = s.run(&[
        "--toolchain",
        "1.96.1",
        "--accept-builtins",
        "--remove-orphans",
        "--write",
    ]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    for script in PLUMBER_SCRIPTS {
        assert!(!s.exists(script), "deleted: {script}");
        let line = format!("deleted    {script}: orphaned by .github/workflows/scan-plumber.yml");
        assert!(r.out.contains(&line), "{line}\n{}", r.out);
    }
}

#[test]
fn remove_orphans_is_refused_before_anything_is_written_when_git_does_not_hold_an_orphan() {
    let s = replaced_workflow();
    std::fs::remove_file(s.repo.path().join(PLUMBER_SCRIPTS[0])).unwrap();
    s.commit_all();
    s.put(PLUMBER_SCRIPTS[0], "echo\n");
    let r = s.run(&[
        "--toolchain",
        "1.96.1",
        "--accept-builtins",
        "--remove-orphans",
        "--write",
    ]);
    assert_eq!(r.code, 3, "{} {}", r.out, r.err);
    assert!(
        r.err.contains(
            "refused: --remove-orphans needs git to hold what it deletes, nothing was written"
        ),
        "{}",
        r.err
    );
    assert!(!s.exists(".scaffold/config.pkl"));
    assert_eq!(s.get(workflow_path!("scan-plumber.yml")), OLD_PLUMBER);
}

#[test]
fn a_rendered_file_keeps_a_script_and_a_kept_seed_counts_with_its_own_text_not_the_scaffolds() {
    let rendered_mise =
        "[tasks.issues]\nrun = \"bash .github/workflows/scripts/plumber-file-issues.sh\"\n";
    let seeded_hk = "// bash .github/workflows/scripts/plumber-pr-comment.sh\n";
    let s = setup_with_presets(
        &[
            (workflow_path!("scan-plumber.yml"), "owned", NEW_PLUMBER),
            ("mise.toml", "owned", rendered_mise),
            ("hk.pkl", "seed", seeded_hk),
        ],
        &[
            (workflow_path!("scan-plumber.yml"), "owned", OLD_PLUMBER),
            ("mise.toml", "owned", rendered_mise),
            ("hk.pkl", "seed", seeded_hk),
        ],
    );
    s.put(workflow_path!("scan-plumber.yml"), OLD_PLUMBER);
    s.put("hk.pkl", "// the repository's own hooks\n");
    for script in PLUMBER_SCRIPTS {
        s.put(script, "echo\n");
    }
    let r = s.run(&["--toolchain", "1.96.1", "--accept-builtins"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    let orphaned: Vec<&str> = r
        .out
        .lines()
        .filter_map(|line| line.strip_prefix("orphaned   "))
        .map(|rest| rest.split(':').next().unwrap_or(rest))
        .collect();
    assert_eq!(
        orphaned,
        vec![
            ".github/workflows/scripts/plumber-gate.sh",
            ".github/workflows/scripts/plumber-pr-comment.sh",
        ],
        "{}",
        r.out
    );
}

#[test]
fn remove_orphans_in_a_dry_run_outside_git_reports_and_refuses_nothing() {
    let s = replaced_workflow();
    let r = s.run(&[
        "--toolchain",
        "1.96.1",
        "--accept-builtins",
        "--remove-orphans",
    ]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(
        r.out.contains(
            "--remove-orphans: --write deletes the 3 orphaned file(s); git must hold them"
        ),
        "{}",
        r.out
    );
    for script in PLUMBER_SCRIPTS {
        assert!(s.exists(script), "{script}");
    }
}

#[test]
fn a_kept_hk_pkl_that_does_not_import_the_shared_steps_is_warned_about() {
    let s = setup(&[
        ("hk.shared.pkl", "owned", "// shared steps\n"),
        ("hk.pkl", "seed", "import \"hk.shared.pkl\" as shared\n"),
    ]);
    s.put("hk.pkl", "local preCommit = new Mapping {}\n");
    let r = s.run(&["--toolchain", "1.96.1"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(
        r.out.contains(
            "warning    hk.pkl is the repository's own and does not import hk.shared.pkl"
        ),
        "{}",
        r.out
    );
    s.put("hk.pkl", "import \"hk.shared.pkl\" as shared\n");
    let r = s.run(&["--toolchain", "1.96.1"]);
    assert!(!r.out.contains("warning    hk.pkl"), "{}", r.out);
}

fn document(r: &Run) -> serde_json::Value {
    serde_json::from_str(&r.out).unwrap_or_else(|e| panic!("not one JSON document: {e}\n{}", r.out))
}

fn notes(doc: &serde_json::Value) -> Vec<(String, String)> {
    doc["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| {
            (
                n["kind"].as_str().unwrap().to_owned(),
                n["text"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn json_prints_one_document_with_every_file_its_differences_and_the_counts() {
    let s = clean();
    s.put("a.toml", "x = 2\n");
    let r = s.run(&["--toolchain", "1.96.1", "--json"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    let doc = document(&r);
    assert_eq!(doc["schema_version"], 1);
    assert_eq!(doc["exit_code"], 0);
    assert_eq!(
        doc["counts"],
        serde_json::json!({"identical": 1, "drifted": 1, "new": 1, "per_repo": 1})
    );
    let files = doc["files"].as_array().unwrap();
    let file = |path: &str| files.iter().find(|f| f["path"] == path).unwrap();
    assert_eq!(file("a.toml")["class"], "drifted");
    assert!(
        file("a.toml")["explanation"]
            .to_string()
            .contains("yours has the line `x = 2`")
    );
    assert_eq!(file("new.toml")["class"], "new");
    assert_eq!(file("README.md")["class"], "per-repo");
    assert_eq!(
        file(workflow_path!("ci.yml"))["equal_as_yaml_different_text"],
        true
    );
    assert!(!s.exists(".scaffold/config.pkl"));
}

#[test]
fn every_labelled_line_of_the_text_report_is_in_the_json_document() {
    let s = replaced_workflow();
    s.put("CHANGELOG.md", "# Changes\n");
    let args = ["--toolchain", "1.96.1", "--accept-builtins"];
    let text = s.run(&args);
    let doc = document(&s.run(&[&args[..], &["--json"]].concat()));
    let as_json = doc.to_string();
    let mut labelled = 0;
    for line in text.out.lines().filter(|l| !l.starts_with(' ')) {
        let Some((label, rest)) = line.split_once(' ') else {
            continue;
        };
        if label.ends_with(':') || rest.is_empty() {
            continue;
        }
        labelled += 1;
        // A file line names its path, an orphan line starts with it, every other line is a note with that text.
        let needle = match label {
            "orphaned" => rest.trim().split(':').next().unwrap(),
            _ => rest.trim(),
        };
        let needle = serde_json::Value::from(needle).to_string();
        assert!(
            as_json.contains(needle.trim_matches('"')),
            "{line}\n{as_json}"
        );
    }
    assert!(labelled > 3, "{}", text.out);
    assert!(!doc["orphans"].as_array().unwrap().is_empty());
}

#[test]
fn json_carries_the_presets_a_dry_run_would_write() {
    let s = drifted();
    let r = s.run(&["--toolchain", "1.96.1", "--as-presets", "--json"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    let doc = document(&r);
    let preset = &doc["presets"][0];
    assert!(preset["path"].as_str().unwrap().starts_with("presets/"));
    assert!(
        preset["target"].is_string() && preset["adds"].is_array(),
        "{doc}"
    );
}

#[test]
fn json_carries_a_renovate_move() {
    let s = renovate();
    let r = s.run(&["--toolchain", "1.96.1", "--json"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    let moved = &document(&r)["renovate_move"];
    assert_eq!(moved["source"], "renovate.json5");
    assert!(moved["preset"].is_string() && moved["carried"].is_array());
    // The move's own Preset is named there only, as in the text.
    assert_eq!(document(&r)["presets"], serde_json::json!([]));
}

#[test]
fn json_carries_the_release_lines_and_warnings_as_notes() {
    let s = clean();
    let r = s.run(&["--toolchain", "1.96.1", "--json"]);
    let notes = notes(&document(&r));
    assert!(notes.iter().any(|(kind, _)| kind == "release"), "{notes:?}");
}

#[test]
fn json_is_refused_with_write_and_nothing_is_written() {
    let s = clean();
    let r = s.run(&["--toolchain", "1.96.1", "--json", "--write"]);
    assert_eq!(r.code, 2, "{} {}", r.out, r.err);
    assert!(
        r.err.contains("--json cannot be used with --write"),
        "{}",
        r.err
    );
    assert!(r.out.is_empty() && !s.exists(".scaffold/config.pkl"));
}

#[test]
fn json_lists_a_kept_preset_beside_a_renovate_move() {
    let s = setup_with_presets(
        &[
            ("a.toml", "owned", "x = 1\n"),
            (".github/renovate.json5", "owned", RENDERED_RENOVATE),
        ],
        &[
            ("a.toml", "owned", "x = 2\n"),
            (".github/renovate.json5", "owned", MOVED_RENOVATE),
        ],
    );
    s.put("a.toml", "x = 2\n");
    s.put("renovate.json5", OLD_RENOVATE);
    let r = s.run(&["--toolchain", "1.96.1", "--as-presets", "--json"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    let presets = &document(&r)["presets"];
    assert_eq!(presets.as_array().unwrap().len(), 1, "{presets}");
    assert_eq!(presets[0]["target"], "a.toml");
}

const OWN_SCRIPT: &str = ".github/scripts/own.sh";

/// A committed repository with a script of its own and one the package moves, and a package with a Builtin on and one off.
/// `extra` goes into the contract.
fn with_own_script(extra: &serde_json::Value) -> Setup {
    let s = setup(&[(".github/scripts/new.sh", "owned", "true\n")]);
    let file = s.bin.path().join("contract.json");
    let mut contract: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    contract["moves"] = serde_json::json!([
        {"from": ".github/scripts/old.sh", "to": ".github/scripts/new.sh", "since": "0.2.0", "reason": "renamed"}
    ]);
    for (key, value) in extra.as_object().unwrap() {
        contract[key] = value.clone();
    }
    std::fs::write(&file, contract.to_string()).unwrap();
    std::fs::write(
        s.bin.path().join("catalog.json"),
        r#"{"builtins":[{"name":"hk","summary":"Renders the hooks","on":true},{"name":"biome","summary":"Formats","on":false,"switchOn":"set `biome = true` in options"}]}"#,
    )
    .unwrap();
    s.put(OWN_SCRIPT, "true\n");
    s.put(".github/scripts/old.sh", "true\n");
    s.commit_all();
    s
}

#[test]
fn a_dry_run_names_the_files_that_need_a_reason_and_the_builtins_that_are_off() {
    let s = with_own_script(&serde_json::json!({"localFiles": []}));
    let r = s.run(&["--toolchain", "1.96.1"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    // The script the package moves is not the repository's own.
    assert!(
        r.out
            .contains("until each of these 1 file(s) of your own has a reason"),
        "{}",
        r.out
    );
    assert!(r.out.contains(&format!("\n  {OWN_SCRIPT}")), "{}", r.out);
    assert!(
        r.out
            .contains("  biome: Formats\n    -> set `biome = true` in options"),
        "{}",
        r.out
    );

    let r = s.run(&["--toolchain", "1.96.1", "--json"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    let found = document(&r);
    assert_eq!(found["own_files"], serde_json::json!([OWN_SCRIPT]));
    let off = found["builtins_off"].as_array().unwrap();
    assert_eq!(off.len(), 1, "{off:?}");
    assert_eq!(off[0]["name"], "biome");
    assert_eq!(off[0]["switch_on"], "set `biome = true` in options");
}

#[test]
fn a_package_without_local_files_asks_for_no_reason() {
    let s = with_own_script(&serde_json::json!({}));
    let r = s.run(&["--toolchain", "1.96.1"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(!r.out.contains("localFiles is on"), "{}", r.out);
}

/// Declares in the contract that the package moved each `(from, to)`.
fn declare_moves(s: &Setup, moves: &[(&str, &str)]) {
    let file = s.bin.path().join("contract.json");
    let mut contract: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    contract["moves"] = moves
        .iter()
        .map(|(from, to)| serde_json::json!({"from": from, "to": to, "since": "0.2.0", "reason": "renamed"}))
        .collect();
    std::fs::write(&file, contract.to_string()).unwrap();
}

/// A repository whose drifted `.plumber.yaml` the package moves to `.github/plumber.yaml`, not in git yet.
fn drifted_and_moved() -> Setup {
    let s = setup(&[(".github/plumber.yaml", "owned", "x: 1\n")]);
    declare_moves(&s, &[(".plumber.yaml", ".github/plumber.yaml")]);
    s.put(".plumber.yaml", "x: 2\n");
    s
}

fn git_out(s: &Setup, args: &[&str]) -> String {
    let mut command = Command::new("git");
    command.arg("-C").arg(s.repo.path()).args(args);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    String::from_utf8(command.output().unwrap().stdout).unwrap()
}

#[test]
fn a_drifted_file_that_also_moves_is_replaced_at_its_new_path_and_git_keeps_the_old_content() {
    for choice in [
        &["--accept-builtins"][..],
        &["--overwrite", ".github/plumber.yaml"],
    ] {
        let s = drifted_and_moved();
        s.commit_all();
        let mut args = vec!["--toolchain", "1.96.1"];
        args.extend_from_slice(choice);

        let r = s.run(&args);
        assert_eq!(r.code, 0, "{} {}", r.out, r.err);
        assert!(r.out.contains("git guard: ok, 1 file(s)"), "{}", r.out);

        args.push("--write");
        let r = s.run(&args);
        assert_eq!(r.code, 0, "{} {}", r.out, r.err);
        assert_eq!(s.get(".github/plumber.yaml"), "x: 1\n");
        assert!(!s.exists(".plumber.yaml"));
        assert_eq!(git_out(&s, &["show", "HEAD:.plumber.yaml"]), "x: 2\n");
        assert!(r.out.ends_with("\n  .github/plumber.yaml"), "{}", r.out);
    }
}

#[test]
fn a_drifted_file_that_also_moves_is_refused_at_the_path_it_has_now_when_git_does_not_hold_it() {
    let s = drifted_and_moved();
    std::fs::remove_file(s.repo.path().join(".plumber.yaml")).unwrap();
    s.put("README.md", "# mine\n");
    s.commit_all();
    s.put(".plumber.yaml", "x: 2\n");
    let r = s.run(&["--toolchain", "1.96.1", "--accept-builtins", "--write"]);
    assert_eq!(r.code, 3, "{} {}", r.out, r.err);
    assert!(
        r.err
            .contains("nothing was written:\n  .plumber.yaml: not tracked by git"),
        "{}",
        r.err
    );
    assert_eq!(s.get(".plumber.yaml"), "x: 2\n");
    assert!(!s.exists(".scaffold/config.pkl"));
}

const OLD_PLUMBER_PATH: &str = ".github/workflows/plumber.yml";

#[test]
fn a_replaced_workflow_that_also_moves_still_reports_the_scripts_it_ran() {
    let s = replaced_workflow();
    declare_moves(
        &s,
        &[(OLD_PLUMBER_PATH, workflow_path!("scan-plumber.yml"))],
    );
    std::fs::rename(
        s.repo.path().join(workflow_path!("scan-plumber.yml")),
        s.repo.path().join(OLD_PLUMBER_PATH),
    )
    .unwrap();
    s.commit_all();
    let r = s.run(&[
        "--toolchain",
        "1.96.1",
        "--accept-builtins",
        "--remove-orphans",
        "--write",
    ]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    for script in PLUMBER_SCRIPTS {
        assert!(!s.exists(script), "{script}\n{}", r.out);
    }
}

#[test]
fn a_seed_that_moves_keeps_the_script_it_names() {
    let script = PLUMBER_SCRIPTS[0];
    let s = setup(&[
        (workflow_path!("scan-plumber.yml"), "owned", NEW_PLUMBER),
        (".github/seed.yml", "seed", "a: 1\n"),
    ]);
    declare_moves(&s, &[("seed.yml", ".github/seed.yml")]);
    s.put(workflow_path!("scan-plumber.yml"), OLD_PLUMBER);
    s.put("seed.yml", &format!("run: {script}\n"));
    s.put(script, "echo\n");
    s.commit_all();
    let r = s.run(&["--toolchain", "1.96.1", "--accept-builtins"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(!r.out.contains("orphaned"), "{}", r.out);
}

#[test]
fn a_file_the_package_moves_is_not_an_orphan_at_its_old_path() {
    let script = PLUMBER_SCRIPTS[0];
    let s = setup(&[
        (workflow_path!("scan-plumber.yml"), "owned", NEW_PLUMBER),
        (".github/scripts/plumber-gate.sh", "owned", "echo\n"),
    ]);
    declare_moves(&s, &[(script, ".github/scripts/plumber-gate.sh")]);
    s.put(workflow_path!("scan-plumber.yml"), OLD_PLUMBER);
    s.put(script, "echo\n");
    s.commit_all();
    let r = s.run(&[
        "--toolchain",
        "1.96.1",
        "--accept-builtins",
        "--remove-orphans",
        "--write",
    ]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(!r.out.contains("orphaned"), "{}", r.out);
    assert!(s.exists(".github/scripts/plumber-gate.sh") && !s.exists(script));
}
