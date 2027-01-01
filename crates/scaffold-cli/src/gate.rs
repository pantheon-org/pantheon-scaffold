//! The gate every command that renders or compares passes first: the runner's and the package's versions and the known-bad list.

use super::releases::load_known_list;
use super::{EXIT_ERROR, EXIT_REFUSED, Env, Flags, Io, VERSION};

pub(super) enum Gate {
    Stop(i32),
    Go(Option<String>),
}

/// The rules checked before anything is rendered or compared.
pub(super) fn gate(
    contract: &scaffold_core::contract::Contract,
    flags: &Flags,
    mode: scaffold_core::preflight::Mode,
    env: &Env,
    io: &mut Io,
) -> Result<Gate, String> {
    use scaffold_core::preflight::{PreflightOptions, package_version_of, preflight};
    let known_bad = match package_version_of(contract.package_uri.as_deref()) {
        Err(message) => {
            io.complain(&message.to_string());
            return Ok(Gate::Stop(EXIT_ERROR));
        }
        // Only a package loaded by version can be on the list; a local package never is.
        Ok(Some(_)) => {
            let loaded = load_known_list(flags, env);
            if let Some(note) = &loaded.note {
                io.complain(&format!("warning: {note}"));
            }
            Some(loaded.list)
        }
        Ok(None) => None,
    };
    // --repair exists to fix a manifest that cannot be read, so it must not read it here.
    let manifest = if flags.repair {
        scaffold_core::manifest::Manifest::empty()
    } else {
        scaffold_core::manifest::read_manifest(&flags.root).map_err(|e| e.to_string())?
    };
    let options = PreflightOptions {
        mode,
        runner_version: VERSION,
        force: flags.force,
        strict: flags.strict,
        known_bad: known_bad.as_ref(),
    };
    let pre = preflight(contract, &manifest, &options);
    for warning in &pre.warnings {
        io.complain(&format!("warning: {warning}"));
    }
    if !pre.errors.is_empty() {
        io.complain(&pre.errors.join("\n"));
        return Ok(Gate::Stop(EXIT_ERROR));
    }
    if !pre.refusals.is_empty() {
        let lines: Vec<String> = pre.refusals.iter().map(|r| format!("  {r}")).collect();
        io.complain(&format!(
            "refused, nothing was written:\n{}",
            lines.join("\n")
        ));
        return Ok(Gate::Stop(EXIT_REFUSED));
    }
    Ok(Gate::Go(pre.package_version))
}

#[cfg(test)]
mod tests {
    use scaffold_core::contract::{Contract, EscapeHatch};

    use super::*;
    use crate::EXIT_OK;
    use crate::testutil::{KNOWN_BAD_PATH, Stub, flags, stub};

    fn known_bad_env(server: &Stub) -> Env {
        Env {
            known_bad_url: Some(format!("{}{KNOWN_BAD_PATH}", server.base)),
            ..Env::default()
        }
    }

    #[test]
    fn a_known_bad_package_warns_and_strict_refuses_it() {
        use scaffold_core::preflight::Mode;
        let server = stub(vec![(
            KNOWN_BAD_PATH,
            200,
            r#"{"versions":[{"version":"0.2.0","reason":"broken"}]}"#.to_owned(),
        )]);
        let repo = tempfile::tempdir().unwrap();
        let f = Flags {
            root: repo.path().to_owned(),
            ..flags(&["render", "x.pkl"])
        };
        let c = contract_with(Some(&uri("0.2.0")));
        let (code, version, err) = gate_env(&c, &f, Mode::Render, &known_bad_env(&server));
        assert_eq!((code, version.as_deref()), (EXIT_OK, Some("0.2.0")));
        assert_eq!(
            err,
            "warning: package 0.2.0 is on the known-bad list: broken\n"
        );
        assert!(
            repo.path().join(".pkl-gen/cache/known-bad.json").exists(),
            "the fetched list is cached"
        );
        let strict = Flags { strict: true, ..f };
        let (code, _, err) = gate_env(&c, &strict, Mode::Render, &known_bad_env(&server));
        assert_eq!(code, EXIT_REFUSED);
        assert_eq!(
            err,
            "refused, nothing was written:\n  package 0.2.0 is on the known-bad list: broken (--strict)\n"
        );
    }

    #[test]
    fn a_package_that_is_not_on_the_list_passes_with_no_warning() {
        use scaffold_core::preflight::Mode;
        let server = stub(vec![(
            KNOWN_BAD_PATH,
            200,
            r#"{"versions":[{"version":"0.1.0","reason":"old"}]}"#.to_owned(),
        )]);
        let repo = tempfile::tempdir().unwrap();
        let f = Flags {
            root: repo.path().to_owned(),
            strict: true,
            ..flags(&["render", "x.pkl"])
        };
        let (code, version, err) = gate_env(
            &contract_with(Some(&uri("0.2.0"))),
            &f,
            Mode::Render,
            &known_bad_env(&server),
        );
        assert_eq!(
            (code, version.as_deref(), err.as_str()),
            (EXIT_OK, Some("0.2.0"), "")
        );
    }

    #[test]
    fn when_the_list_cannot_be_fetched_the_cached_copy_is_used_and_the_run_goes_on() {
        use scaffold_core::preflight::Mode;
        let repo = tempfile::tempdir().unwrap();
        let cache = repo.path().join(".pkl-gen/cache");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(
            cache.join("known-bad.json"),
            r#"{"versions":[{"version":"0.2.0","reason":"from the cache"}]}"#,
        )
        .unwrap();
        let server = stub(vec![(KNOWN_BAD_PATH, 500, "boom".to_owned())]);
        let f = Flags {
            root: repo.path().to_owned(),
            ..flags(&["render", "x.pkl"])
        };
        let (code, _, err) = gate_env(
            &contract_with(Some(&uri("0.2.0"))),
            &f,
            Mode::Render,
            &known_bad_env(&server),
        );
        assert_eq!(code, EXIT_OK);
        assert_eq!(
            err,
            "warning: known-bad list: the fetch failed (HTTP 500), using the cached list\nwarning: package 0.2.0 is on the known-bad list: from the cache\n"
        );
    }

    fn contract_with(uri: Option<&str>) -> Contract {
        Contract {
            schema_version: 1,
            files: vec![],
            pins: vec![],
            escape_hatch: EscapeHatch {
                uses: 0,
                constructs: 0,
            },
            package_uri: uri.map(str::to_owned),
            requires: None,
            security_builtins: None,
            builtin_tools: None,
            duplicate_ignore: None,
            local_files: None,
            presets: None,
            deprecations: None,
            moves: None,
            renamed_workflows: None,
            security_settings: None,
        }
    }

    fn uri(version: &str) -> String {
        format!(
            "package://github.com/pantheon-org/pantheon-scaffold/releases/download/v{version}/pantheon-scaffold@{version}#/Config.pkl"
        )
    }

    /// An address nothing listens on, so a test that reaches for the known-bad list fails fast and offline.
    const NOWHERE: &str = "http://127.0.0.1:1/known-bad.json";

    fn gate_env(
        contract: &Contract,
        flags: &Flags,
        mode: scaffold_core::preflight::Mode,
        env: &Env,
    ) -> (i32, Option<String>, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut io = Io {
            out: &mut out,
            err: &mut err,
            notes: None,
        };
        let result = gate(contract, flags, mode, env, &mut io).unwrap();
        let text = String::from_utf8(err).unwrap();
        match result {
            Gate::Stop(code) => (code, None, text),
            Gate::Go(version) => (EXIT_OK, version, text),
        }
    }

    fn gate_with(
        contract: &Contract,
        flags: &Flags,
        mode: scaffold_core::preflight::Mode,
    ) -> (i32, Option<String>, String) {
        let env = Env {
            known_bad_url: Some(NOWHERE.to_owned()),
            ..Env::default()
        };
        gate_env(contract, flags, mode, &env)
    }

    #[test]
    fn the_gate_passes_the_package_version_on_and_falls_back_when_the_known_bad_list_cannot_be_fetched()
     {
        let repo = tempfile::tempdir().unwrap();
        let f = Flags {
            root: repo.path().to_owned(),
            ..flags(&["render", "x.pkl"])
        };
        let (code, version, err) = gate_with(
            &contract_with(Some(&uri("0.2.0"))),
            &f,
            scaffold_core::preflight::Mode::Render,
        );
        assert_eq!((code, version.as_deref()), (EXIT_OK, Some("0.2.0")));
        assert!(
            err.starts_with("warning: known-bad list: the fetch failed (")
                && err.ends_with("), using the bundled snapshot\n"),
            "{err}"
        );
        let (_, version, err) = gate_with(
            &contract_with(None),
            &f,
            scaffold_core::preflight::Mode::Render,
        );
        assert_eq!(
            (version, err.as_str()),
            (None, ""),
            "a local package never looks the list up"
        );
        assert!(
            !repo.path().join(".pkl-gen/cache").exists(),
            "nothing was fetched, so nothing was cached"
        );
    }

    #[test]
    fn the_gate_refuses_an_older_package_than_the_last_render_and_check_only_warns() {
        let repo = tempfile::tempdir().unwrap();
        let mut manifest = scaffold_core::manifest::Manifest::empty();
        manifest.package_version = Some("0.3.0".into());
        std::fs::create_dir_all(repo.path().join(".pkl-gen")).unwrap();
        std::fs::write(
            repo.path().join(".pkl-gen/manifest.json"),
            scaffold_core::manifest::serialise_manifest(&manifest),
        )
        .unwrap();
        let f = Flags {
            root: repo.path().to_owned(),
            ..flags(&["render", "x.pkl"])
        };
        let c = contract_with(Some(&uri("0.2.0")));
        let (code, _, err) = gate_with(&c, &f, scaffold_core::preflight::Mode::Render);
        assert_eq!(code, EXIT_REFUSED);
        assert!(
            err.contains("refused, nothing was written:\n  package 0.2.0 is older than 0.3.0"),
            "{err}"
        );
        let forced = Flags { force: true, ..f };
        let (code, _, err) = gate_with(&c, &forced, scaffold_core::preflight::Mode::Render);
        assert_eq!(code, EXIT_OK);
        assert!(
            err.contains("warning: package 0.2.0 is older than 0.3.0"),
            "{err}"
        );
        let (code, _, _) = gate_with(&c, &forced, scaffold_core::preflight::Mode::Check);
        assert_eq!(code, EXIT_OK);
    }

    #[test]
    fn the_gate_stops_with_an_error_for_a_runner_that_is_too_old_or_a_bad_package_uri() {
        let repo = tempfile::tempdir().unwrap();
        let f = Flags {
            root: repo.path().to_owned(),
            ..flags(&["render", "x.pkl"])
        };
        let mut c = contract_with(None);
        c.requires = Some(scaffold_core::contract::Requires {
            runner: "99.0.0".into(),
        });
        let (code, _, err) = gate_with(&c, &f, scaffold_core::preflight::Mode::Render);
        assert_eq!(code, EXIT_ERROR);
        assert_eq!(
            err,
            format!(
                "runner {VERSION} is older than the 99.0.0 this package requires, upgrade the runner\n"
            )
        );
        let bad = contract_with(Some("package://github.com/x/y#/Config.pkl"));
        let (code, _, err) = gate_with(&bad, &f, scaffold_core::preflight::Mode::Render);
        assert_eq!(code, EXIT_ERROR);
        assert_eq!(
            err,
            "package://github.com/x/y#/Config.pkl: the package URI has no readable version\n"
        );
    }

    #[test]
    fn a_disabled_security_builtin_is_a_warning_and_repair_does_not_read_the_manifest() {
        let repo = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(repo.path().join(".pkl-gen")).unwrap();
        std::fs::write(repo.path().join(".pkl-gen/manifest.json"), "{").unwrap();
        let f = Flags {
            root: repo.path().to_owned(),
            repair: true,
            ..flags(&["render", "x.pkl"])
        };
        let mut c = contract_with(None);
        c.security_builtins = Some(vec![scaffold_core::contract::SecurityBuiltin {
            name: "codeql".into(),
            enabled: false,
        }]);
        let (code, _, err) = gate_with(&c, &f, scaffold_core::preflight::Mode::Render);
        assert_eq!(code, EXIT_OK);
        assert_eq!(
            err,
            "warning: required Security builtin codeql is disabled\n"
        );
    }
}
