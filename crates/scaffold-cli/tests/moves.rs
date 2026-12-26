//! A moved file (ADR-0074) through the real binary, with a fake `pkl` on the PATH that answers with a contract listing one move.
//! The rules of the move itself are the tests of `scaffold_core::path_moves`.

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

const FAKE_PKL: &str = r#"#!/bin/sh
echo "$*" >> "$0.calls"
# cat, not echo: dash's echo would turn the JSON's \n into a line break.
cat <<'JSON'
{"schemaVersion":4,"files":[{"path":".scaffold/deny.toml","class":"owned","mode":"0644","content":"a = 1\n"}],"pins":[],"escapeHatch":{"uses":0,"constructs":0},"moves":[{"from":"deny.toml","to":".scaffold/deny.toml","since":"0.11.0","reason":"consumer config lives under .scaffold/"}]}
JSON
"#;

struct Setup {
    bin: tempfile::TempDir,
    repo: tempfile::TempDir,
}

fn git(root: &Path, args: &[&str]) {
    let mut command = Command::new("git");
    command.arg("-C").arg(root).args(args);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    assert!(command.output().unwrap().status.success(), "git {args:?}");
}

/// A committed consumer repository that still has `deny.toml` at its root.
fn setup() -> Setup {
    let bin = tempfile::tempdir().unwrap();
    let pkl = bin.path().join("pkl");
    std::fs::write(&pkl, FAKE_PKL).unwrap();
    std::fs::set_permissions(&pkl, std::fs::Permissions::from_mode(0o755)).unwrap();
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    // releaseAutomerge is answered, so `--strict` has only the move to say something about.
    std::fs::write(
        root.join("scaffold.pkl"),
        "amends \"x\"\nreleaseAutomerge = \"variable\"\n",
    )
    .unwrap();
    std::fs::write(root.join("deny.toml"), "a = 1\n").unwrap();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "test"]);
    git(root, &["config", "user.email", "test@example.invalid"]);
    // The config moves to `.scaffold/` first (ADR-0062), so it is put there already.
    std::fs::create_dir(root.join(".scaffold")).unwrap();
    std::fs::rename(root.join("scaffold.pkl"), root.join(".scaffold/config.pkl")).unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "initial"]);
    Setup { bin, repo }
}

impl Setup {
    fn run(&self, args: &[&str]) -> (i32, String, String) {
        self.run_with_base(args, "")
    }

    fn run_with_base(&self, args: &[&str], base: &str) -> (i32, String, String) {
        let path = format!(
            "{}:{}",
            self.bin.path().display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let out = Command::new(env!("CARGO_BIN_EXE_pantheon-scaffold"))
            .args(args)
            .current_dir(self.repo.path())
            .env("PATH", path)
            .env("PANTHEON_SCAFFOLD_RELEASE_BASE", base)
            .output()
            .unwrap();
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn has(&self, path: &str) -> bool {
        self.repo.path().join(path).exists()
    }
}

#[test]
fn check_fails_with_exit_4_and_names_the_path_and_the_fix() {
    let (code, _, err) = setup().run(&["check"]);
    assert_eq!(code, 4, "{err}");
    assert!(
        err.contains("deny.toml is at a path retired in 0.11.0 (now .scaffold/deny.toml)"),
        "{err}"
    );
    assert!(err.contains("pantheon-scaffold render"), "{err}");
}

#[test]
fn a_dry_run_lists_the_move_warns_and_fails_under_strict() {
    let s = setup();
    let (code, out, err) = s.run(&["render", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("move      deny.toml -> .scaffold/deny.toml"),
        "{out}"
    );
    assert!(
        err.contains("warning: deny.toml is at a path retired"),
        "{err}"
    );
    let (code, _, err) = s.run(&["render", "--dry-run", "--strict"]);
    assert_eq!(code, 3, "{err}");
    assert!(s.has("deny.toml"));
}

#[test]
fn render_moves_the_file_and_check_then_passes() {
    let s = setup();
    let (code, out, err) = s.run(&["render", "--strict"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!err.contains("retired"), "{err}");
    assert!(!s.has("deny.toml") && s.has(".scaffold/deny.toml"));
    let (code, out, err) = s.run(&["check"]);
    assert_eq!(code, 0, "{out}{err}");
}

/// A `mise` that renders with the binary under test, as the new runner would.
fn fake_new_runner(s: &Setup) {
    let mise = s.bin.path().join("mise");
    std::fs::write(
        &mise,
        format!(
            "#!/bin/sh\nif [ \"$1\" = x ]; then shift 3; echo \"$MISE_TRUSTED_CONFIG_PATHS\" \"$*\" >> \"$0.calls\"; exec \"{}\" \"$@\"; fi\nexit 0\n",
            env!("CARGO_BIN_EXE_pantheon-scaffold")
        ),
    )
    .unwrap();
    std::fs::set_permissions(&mise, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A committed repository pinned to 0.1.0 with a release 0.2.0 to move to.
fn upgradable() -> (Setup, String) {
    let s = setup();
    fake_new_runner(&s);
    let root = s.repo.path();
    std::fs::write(root.join(".scaffold/config.pkl"), pin("0.1.0", 'a')).unwrap();
    std::fs::write(
        root.join(".mise.toml"),
        "[tools]\n\"github:pantheon-org/pantheon-scaffold\" = \"0.1.0\"\n",
    )
    .unwrap();
    let gh = s.bin.path().join("gh");
    std::fs::write(&gh, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let release = format!("{}  pantheon-scaffold@0.2.0\n", "c".repeat(64));
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "pinned"]);
    (s, serve(release))
}

fn pin(v: &str, c: char) -> String {
    format!(
        "amends \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v{v}/pantheon-scaffold@{v}::sha256:{}#/Config.pkl\"\n\nreleaseAutomerge = \"variable\"\n",
        c.to_string().repeat(64)
    )
}

#[test]
fn an_upgrade_dry_run_prints_the_plan_of_the_new_runner_and_writes_nothing() {
    let (s, base) = upgradable();
    let root = s.repo.path();
    let (code, out, err) = s.run_with_base(
        &[
            "upgrade",
            "0.2.0",
            "--dry-run",
            "--cache-dir",
            "/tmp/preview-cache",
        ],
        &base,
    );
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("move      deny.toml -> .scaffold/deny.toml"),
        "{out}{err}"
    );
    assert!(s.has("deny.toml") && !s.has(".scaffold/deny.toml"));
    // The copy is evaluated with the options of this command line, and `mise` is told to trust its folder.
    let calls = |name: &str| std::fs::read_to_string(s.bin.path().join(name)).unwrap();
    assert!(calls("pkl.calls").contains("--cache-dir /tmp/preview-cache"));
    let render = calls("mise.calls");
    let (trusted, args) = render.trim().split_once(' ').unwrap();
    assert!(
        args.contains(&format!("--root {trusted} --dry-run")),
        "{render}"
    );
    assert_eq!(
        std::fs::read_to_string(root.join(".scaffold/config.pkl")).unwrap(),
        pin("0.1.0", 'a')
    );
}

#[test]
fn a_real_upgrade_moves_the_file_although_the_pins_are_not_committed_yet() {
    let (s, base) = upgradable();
    let (code, out, err) = s.run_with_base(&["upgrade", "0.2.0"], &base);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        !s.has("deny.toml") && s.has(".scaffold/deny.toml"),
        "{out}{err}"
    );
}

/// Answers every request with `body`.
fn serve(body: String) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        while let Ok((mut stream, _)) = listener.accept() {
            let mut request = [0u8; 4096];
            let _ = stream.read(&mut request);
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    base
}

/// A `gh` that accepts, or refuses, every attestation.
fn fake_gh(s: &Setup, exit: i32) {
    fake(s, "gh", &format!("#!/bin/sh\nexit {exit}\n"));
}

fn fake(s: &Setup, name: &str, script: &str) {
    let path = s.bin.path().join(name);
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A committed repository pinned to 0.11.0, which has moved `deny.toml`, with a release 0.10.0 to go back to.
fn downgradable(config: &str) -> (Setup, String) {
    let s = setup();
    let root = s.repo.path();
    std::fs::write(root.join(".scaffold/config.pkl"), config).unwrap();
    std::fs::write(
        root.join(".mise.toml"),
        "[tools]\n\"github:pantheon-org/pantheon-scaffold\" = \"0.11.0\"\n",
    )
    .unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "pinned"]);
    assert_eq!(s.run(&["render"]).0, 0);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "moved"]);
    assert!(!s.has("deny.toml") && s.has(".scaffold/deny.toml"));
    fake_gh(&s, 0);
    fake(&s, "mise", "#!/bin/sh\nexit 0\n");
    let base = serve(format!("{}  pantheon-scaffold@0.10.0\n", "c".repeat(64)));
    (s, base)
}

/// The index and the work tree against the last commit: empty when there is nothing to clean up.
fn status(s: &Setup) -> String {
    let mut command = Command::new("git");
    command.arg("-C").arg(s.repo.path());
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    let out = command.args(["status", "--porcelain"]).output().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap()
}

const BACK: &str = "move .scaffold/deny.toml -> deny.toml";

#[test]
fn a_downgrade_with_force_moves_the_file_back() {
    let (s, base) = downgradable(&pin("0.11.0", 'a'));
    let (code, out, err) = s.run_with_base(&["upgrade", "0.10.0", "--force", "--no-render"], &base);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(&format!("changed  {BACK}")), "{out}{err}");
    assert!(s.has("deny.toml") && !s.has(".scaffold/deny.toml"));
    let read = |path: &str| std::fs::read_to_string(s.repo.path().join(path)).unwrap();
    assert!(read(".scaffold/config.pkl").contains("@0.10.0"));
    assert!(read(".scaffold/manifest.json").contains("\"deny.toml\""));
}

#[test]
fn a_downgrade_dry_run_lists_the_move_and_plans_from_a_copy_where_it_is_made() {
    let (s, base) = downgradable(&pin("0.11.0", 'a'));
    fake(
        &s,
        "mise",
        "#!/bin/sh\nif [ \"$1\" = x ]; then ls -A . .scaffold > \"$0.seen\"; fi\nexit 0\n",
    );
    let (code, out, err) = s.run_with_base(&["upgrade", "0.10.0", "--force", "--dry-run"], &base);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(&format!("would change  {BACK}")), "{out}{err}");
    assert_eq!(status(&s), "");
    assert!(s.has(".scaffold/deny.toml"));
    // The older runner plans what it would render after the move, so it finds the file where it knows it.
    let seen = std::fs::read_to_string(s.bin.path().join("mise.seen")).unwrap();
    let (root, folder) = seen.split_once(".scaffold:").unwrap();
    assert!(root.contains("deny.toml"), "{seen}");
    assert!(!folder.contains("deny.toml"), "{seen}");
}

#[test]
fn a_downgrade_whose_release_cannot_be_verified_leaves_the_repository_as_it_was() {
    let (s, base) = downgradable(&pin("0.11.0", 'a'));
    let args = ["upgrade", "0.10.0", "--force"];
    let other = serve("garbage\n".to_owned());
    for (base, why) in [
        ("http://127.0.0.1:9", "could not fetch"),
        (other.as_str(), "checksum"),
    ] {
        let (code, out, err) = s.run_with_base(&args, base);
        assert_eq!(code, 1, "{out}{err}");
        assert!(err.contains(why), "{out}{err}");
        assert_eq!(status(&s), "", "{out}{err}");
    }
    fake_gh(&s, 1);
    let (code, out, err) = s.run_with_base(&args, &base);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("attestation check failed"), "{out}{err}");
    assert_eq!(status(&s), "", "{out}{err}");
}

#[test]
fn a_downgrade_refused_by_strict_moves_nothing() {
    let unset = pin("0.11.0", 'a').replace("releaseAutomerge = \"variable\"\n", "");
    let (s, base) = downgradable(&unset);
    let (code, out, err) = s.run_with_base(&["upgrade", "0.10.0", "--force", "--strict"], &base);
    assert_eq!(code, 3, "{out}{err}");
    assert!(err.contains("refused, nothing was changed"), "{out}{err}");
    assert_eq!(status(&s), "", "{out}{err}");
    assert!(s.has(".scaffold/deny.toml") && !s.has("deny.toml"));
}

#[test]
fn a_downgrade_that_fails_after_the_move_puts_the_file_the_index_and_the_manifest_back() {
    // Each script fails its step only once the file is back at the root, so a pass proves that the move was made and undone.
    let step = |name: &str| {
        format!("#!/bin/sh\nif [ \"$1\" = {name} ] && [ -f deny.toml ]; then exit 7; fi\nexit 0\n")
    };
    let pkl = FAKE_PKL.replacen(
        "\n",
        "\nif grep -q '@0.10.0' config.pkl .scaffold/config.pkl 2>/dev/null; then echo 'no such module' >&2; exit 1; fi\n",
        1,
    );
    for (tool, script, why) in [
        ("mise", step("install"), "mise install failed (exit 7)"),
        ("mise", step("lock"), "mise lock failed (exit 7)"),
        ("pkl", pkl, "does not evaluate with 0.10.0"),
    ] {
        let (s, base) = downgradable(&pin("0.11.0", 'a'));
        fake(&s, tool, &script);
        let (code, out, err) = s.run_with_base(&["upgrade", "0.10.0", "--force"], &base);
        assert_eq!(code, 1, "{out}{err}");
        assert!(err.contains(why), "{out}{err}");
        assert_eq!(status(&s), "", "{out}{err}");
        assert!(s.has(".scaffold/deny.toml") && !s.has("deny.toml"));
    }
}

#[test]
fn a_downgrade_refuses_an_uncommitted_edit_of_a_moved_file_and_keeps_it() {
    let (s, base) = downgradable(&pin("0.11.0", 'a'));
    let file = s.repo.path().join(".scaffold/deny.toml");
    std::fs::write(&file, "mine = 1\n").unwrap();
    let (code, out, err) = s.run_with_base(&["upgrade", "0.10.0", "--force"], &base);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("commit or stash first"), "{out}{err}");
    assert_eq!(status(&s), " M .scaffold/deny.toml\n");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "mine = 1\n");
}

#[test]
fn the_packages_own_repository_moves_nothing() {
    let s = setup();
    let root = s.repo.path();
    std::fs::create_dir(root.join("pkl")).unwrap();
    std::fs::write(root.join("pkl/PklProject"), "").unwrap();
    std::fs::write(root.join("pkl/Config.pkl"), "").unwrap();
    std::fs::remove_file(root.join(".scaffold/config.pkl")).unwrap();
    std::fs::write(
        root.join("scaffold.pkl"),
        "amends \"pkl/Config.pkl\"\nreleaseAutomerge = \"variable\"\n",
    )
    .unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "package repository"]);
    let (code, out, err) = s.run(&["render"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("move "), "{out}");
    assert!(s.has("deny.toml") && s.has(".scaffold/deny.toml"));
    assert_eq!(s.run(&["check"]).0, 0);
}
