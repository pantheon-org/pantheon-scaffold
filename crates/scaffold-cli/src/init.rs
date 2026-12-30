//! `init`: write the config of a new project once, and render it.

use scaffold_core::relocate::NEW_CONFIG;

use super::adopt::{Prepared, prepare, write_new};
use super::telemetry::show_first_report;
use super::{EXIT_OK, EXIT_REFUSED, Env, Flags, Io, say_settings_hint};

pub(super) fn run_init(flags: &Flags, env: &Env, io: &mut Io) -> Result<i32, String> {
    use scaffold_core::apply::{Kind, Options, apply};
    let Prepared {
        text,
        contract,
        package_version,
        request,
        ..
    } = match prepare("init", flags, env, io)? {
        Ok(prepared) => prepared,
        Err(code) => return Ok(code),
    };
    let config_path = flags.root.join(NEW_CONFIG);
    let telemetry = request.telemetry == Some(true);
    let render = |dry_run| Options {
        dry_run,
        package_version: package_version.clone(),
        ..Options::default()
    };
    let plan = apply(&contract, &flags.root, &render(true)).map_err(|e| e.to_string())?;
    let refused = |refusals: &[String], io: &mut Io| {
        let lines: Vec<String> = refusals.iter().map(|r| format!("  {r}")).collect();
        io.complain(&format!(
            "refused {} file(s), nothing was written:\n{}",
            refusals.len(),
            lines.join("\n")
        ));
        EXIT_REFUSED
    };
    if !plan.refusals.is_empty() {
        return Ok(refused(&plan.refusals, io));
    }
    if !flags.write {
        io.say(".scaffold/config.pkl would be written:");
        io.say(text.trim_end());
        for action in &plan.actions {
            io.say(&format!("{:<9} {}", action.kind.name(), action.path));
        }
        let files = plan
            .actions
            .iter()
            .filter(|a| matches!(a.kind, Kind::Create | Kind::Update | Kind::Seed))
            .count();
        io.say(&format!(
            "dry run: init would write .scaffold/config.pkl and {files} file(s). Run again with --write to write them."
        ));
        return Ok(EXIT_OK);
    }
    write_new(&config_path, &text)?;
    let report = match apply(&contract, &flags.root, &render(false)) {
        Ok(report) => report,
        Err(e) => {
            let _ = std::fs::remove_file(&config_path);
            return Err(e.to_string());
        }
    };
    if !report.refusals.is_empty() {
        let _ = std::fs::remove_file(&config_path);
        return Ok(refused(&report.refusals, io));
    }
    for action in &report.actions {
        io.say(&format!("{:<9} {}", action.kind.name(), action.path));
    }
    io.say(&format!(
        "init: wrote .scaffold/config.pkl and {} file(s). Next: run mise lock, then commit.",
        report.written
    ));
    if telemetry {
        show_first_report(&config_path, flags, env, &contract, io);
    }
    say_settings_hint(&contract, io);
    Ok(EXIT_OK)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use scaffold_core::workflow_path;

    use super::*;
    use crate::testutil::{git, go, here, in_project, package};
    use crate::{EXIT_ERROR, EXIT_USAGE};

    // `init`, against the package in this checkout (no release, no attestation).
    fn init_in(dir: &Path, extra: &[&str]) -> (i32, String, String) {
        let (package, root) = (package(), dir.display().to_string());
        let mut items = vec![
            "init",
            "--root",
            root.as_str(),
            "--allow-local-package",
            package.as_str(),
        ];
        items.extend_from_slice(extra);
        go(&items, &here())
    }

    #[test]
    fn init_defaults_to_typescript_and_only_the_rust_ecosystem_needs_a_toolchain() {
        let dir = tempfile::tempdir().expect("a directory");
        let (code, out, err) = init_in(dir.path(), &[]);
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        assert!(out.contains("ecosystem = \"typescript\""), "{out}");
        assert!(!out.contains("rust-toolchain.toml"), "{out}");
        assert!(!out.contains("rust-ci.yml"), "{out}");

        let (code, out, err) = init_in(dir.path(), &["--ecosystem", "rust"]);
        assert_eq!((code, out.as_str()), (EXIT_USAGE, ""));
        assert!(
            err.starts_with(
                "init needs --toolchain with --ecosystem rust, for example --toolchain 1.96.1"
            ),
            "{err}"
        );
        let (code, _, err) = init_in(dir.path(), &["--toolchain", "1.96.1", "--binary"]);
        assert_eq!(code, EXIT_USAGE);
        assert!(err.starts_with("--binary needs --crate-name"), "{err}");
        assert!(!dir.path().join("scaffold.pkl").exists());
    }

    #[test]
    fn init_is_a_dry_run_unless_told_to_write_and_shows_the_config_and_the_files() {
        let dir = tempfile::tempdir().expect("a directory");
        let (code, out, err) = init_in(dir.path(), &["--toolchain", "1.96.1"]);
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        assert!(
            out.starts_with(
                ".scaffold/config.pkl would be written:\n// Written by `pantheon-scaffold init`."
            ),
            "{out}"
        );
        assert!(out.contains("\ncreate    .mise.toml\n"), "{out}");
        assert!(out.contains("\nseed      mise.toml\n"), "{out}");
        assert!(out.contains("\nseed      hk.pkl\n"), "{out}");
        assert!(
            out.trim_end()
                .ends_with("Run again with --write to write them."),
            "{out}"
        );
        assert!(
            out.contains("dry run: init would write .scaffold/config.pkl and "),
            "{out}"
        );
        assert!(!out.contains("settings check"), "a dry run: {out}");
        assert_eq!(
            std::fs::read_dir(dir.path()).expect("a listing").count(),
            0,
            "a dry run writes nothing"
        );
    }

    #[test]
    fn init_with_write_creates_the_config_and_the_files_and_check_then_passes() {
        let dir = tempfile::tempdir().expect("a directory");
        git(dir.path(), &["init", "-q"]);
        let (code, out, err) = init_in(dir.path(), &["--toolchain", "1.96.1", "--write"]);
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        assert!(out.contains("create    .mise.toml\n"), "{out}");
        assert!(out.contains("seed      mise.toml\n"), "{out}");
        assert!(
            out.contains("Next: run mise lock, then commit.\nSecurity settings: run `pantheon-scaffold settings check`"),
            "{out}"
        );
        assert!(
            out.lines()
                .last()
                .unwrap()
                .starts_with("Security settings: "),
            "{out}"
        );
        assert!(
            out.contains("init: wrote .scaffold/config.pkl and "),
            "{out}"
        );
        for file in [
            ".scaffold/config.pkl",
            ".mise.toml",
            "mise.toml",
            "rust-toolchain.toml",
            ".scaffold/manifest.json",
            workflow_path!("ci-testing.yml"),
        ] {
            assert!(dir.path().join(file).exists(), "{file}");
        }
        let (code, out, _) = in_project("check", &[], dir.path());
        assert_eq!(code, EXIT_OK, "{out}");
        let (code, out, _) = in_project("render", &[], dir.path());
        assert_eq!(code, EXIT_OK);
        assert!(out.ends_with("written 0 file(s), deleted 0\n"), "{out}");
    }

    #[test]
    fn init_never_overwrites_a_scaffold_pkl() {
        let dir = tempfile::tempdir().expect("a directory");
        std::fs::write(dir.path().join("scaffold.pkl"), "mine\n").expect("a file");
        let (code, out, err) = init_in(dir.path(), &["--toolchain", "1.96.1", "--write"]);
        assert_eq!((code, out.as_str()), (EXIT_REFUSED, ""));
        assert!(err.starts_with("scaffold.pkl already exists in "), "{err}");
        assert!(err.contains("init writes it once"), "{err}");
        assert_eq!(
            std::fs::read_to_string(dir.path().join("scaffold.pkl")).expect("the file"),
            "mine\n"
        );
        assert!(!dir.path().join("mise.toml").exists());
        assert!(!dir.path().join(".mise.toml").exists());
    }

    #[test]
    fn init_that_would_overwrite_a_file_is_refused_and_writes_nothing_not_even_the_config() {
        let dir = tempfile::tempdir().expect("a directory");
        std::fs::write(dir.path().join(".gitignore"), "target/\n").expect("a file");
        for extra in [
            vec!["--toolchain", "1.96.1"],
            vec!["--toolchain", "1.96.1", "--write"],
        ] {
            let (code, _, err) = init_in(dir.path(), &extra);
            assert_eq!(code, EXIT_REFUSED, "{extra:?}");
            assert!(err.starts_with("refused 1 file(s), nothing was written:\n  .gitignore: already exists and differs"), "{err}");
        }
        assert!(!dir.path().join("scaffold.pkl").exists());
        assert!(!dir.path().join("mise.toml").exists());
        assert!(!dir.path().join(".mise.toml").exists());
    }

    #[test]
    fn init_that_fails_after_writing_the_config_takes_it_back() {
        let dir = tempfile::tempdir().expect("a directory");
        // A render that is held by another process: the plan passes, the real write cannot take the lock.
        std::fs::create_dir_all(dir.path().join(".pkl-gen")).expect("a directory");
        std::fs::write(
            dir.path().join(".pkl-gen/lock"),
            format!(
                "{{\"pid\":{},\"started\":\"{}\"}}",
                std::process::id(),
                time::OffsetDateTime::now_utc()
                    .format(&time::format_description::well_known::Rfc3339)
                    .expect("a time")
            ),
        )
        .expect("a lock");
        let (code, _, err) = init_in(dir.path(), &["--toolchain", "1.96.1", "--write"]);
        assert_eq!(code, EXIT_ERROR, "{err}");
        assert!(err.contains(".pkl-gen/lock is held"), "{err}");
        assert!(!dir.path().join("scaffold.pkl").exists());
    }
}
