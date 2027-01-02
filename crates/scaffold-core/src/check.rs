//! Compares the render with the files on disk and writes nothing. Ported from `runner/src/check.ts`.

use crate::contract::ContractError;
use crate::paths::PathError;
use std::path::Path;

use crate::contract::{Contract, FileClass, Mode};
use crate::mode::ModeSource;
use crate::paths::resolve_inside;
use crate::render::{final_content, short_diff};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Missing,
    Different,
    Mode,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Drift {
    pub path: String,
    pub reason: Reason,
    pub diff: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Checked {
    pub drift: Vec<Drift>,
    pub checked: usize,
}

/// Why the files could not be compared.
#[derive(Debug)]
#[non_exhaustive]
pub enum CheckError {
    /// A contract path the runner will not touch.
    Path(PathError),
    /// A file whose content cannot be rendered.
    Content(ContractError),
    /// An owned file, or its mode, could not be read.
    Read {
        path: String,
        source: std::io::Error,
    },
    /// The mode of an owned file could not be found.
    Mode { path: String, message: String },
}

impl std::fmt::Display for CheckError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Path(cause) => cause.fmt(f),
            Self::Content(cause) => cause.fmt(f),
            Self::Read { path, source } => write!(f, "{path}: {source}"),
            Self::Mode { path, message } => write!(f, "{path}: {message}"),
        }
    }
}

impl std::error::Error for CheckError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Path(cause) => Some(cause),
            Self::Content(cause) => Some(cause),
            Self::Read { source, .. } => Some(source),
            Self::Mode { .. } => None,
        }
    }
}

/// Seed and external files are skipped: only owned files can drift.
///
/// # Errors
/// Returns an error when a contract path escapes the repository, a file's content cannot be rendered, or an owned file or its metadata cannot be read.
pub fn check(contract: &Contract, root: &Path) -> Result<Checked, CheckError> {
    check_with(contract, root, cfg!(windows))
}

/// [`check`], with the Windows line-ending rule chosen by the caller so Linux can test it.
fn check_with(
    contract: &Contract,
    root: &Path,
    tolerate_crlf: bool,
) -> Result<Checked, CheckError> {
    let source = ModeSource::of(root);
    let mut drift = Vec::new();
    let mut checked = 0;
    for f in contract
        .files
        .iter()
        .filter(|f| f.class == FileClass::Owned)
    {
        checked += 1;
        let abs = resolve_inside(root, &f.path).map_err(CheckError::Path)?;
        let expected = final_content(f, &contract.pins).map_err(CheckError::Content)?;
        if !abs.exists() {
            drift.push(Drift {
                path: f.path.clone(),
                reason: Reason::Missing,
                diff: String::new(),
            });
            continue;
        }
        let bytes = std::fs::read(&abs).map_err(|source| CheckError::Read {
            path: f.path.clone(),
            source,
        })?;
        let raw = String::from_utf8_lossy(&bytes);
        let actual = if tolerate_crlf {
            raw.replace("\r\n", "\n")
        } else {
            raw.to_string()
        };
        if actual != expected {
            let note = if actual != raw {
                "    (CRLF line endings read as LF)\n"
            } else {
                ""
            };
            drift.push(Drift {
                path: f.path.clone(),
                reason: Reason::Different,
                diff: format!("{note}{}", short_diff(&actual, &expected, 6)),
            });
            continue;
        }
        let wants_exec = f.mode == Mode::Executable;
        // An untracked file has no mode in the index, so only its content is checked (ADR-0055).
        let is_exec = source
            .is_executable(root, &f.path, &abs)
            .map_err(|e| CheckError::Mode {
                path: f.path.clone(),
                message: e.to_string(),
            })?;
        if let Some(is_exec) = is_exec.filter(|is_exec| *is_exec != wants_exec) {
            let name = |exec: bool| if exec { "executable" } else { "not executable" };
            drift.push(Drift {
                path: f.path.clone(),
                reason: Reason::Mode,
                diff: format!("    expected {}, found {}", name(wants_exec), name(is_exec)),
            });
        }
    }
    Ok(Checked { drift, checked })
}

#[cfg(test)]
mod tests {
    use crate::workflow_path;

    use super::*;
    use crate::contract::{Mode, Pin};
    use crate::testutil::{contract_of, external, owned, put, seed};
    use std::os::unix::fs::PermissionsExt;

    fn tmp() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    /// What a render leaves behind: every owned file with its content and mode.
    fn rendered(root: &Path, contract: &Contract) {
        for f in &contract.files {
            if let Some(content) = &f.content {
                put(root, &f.path, content);
                let mode = if f.mode == Mode::Executable {
                    0o755
                } else {
                    0o644
                };
                std::fs::set_permissions(root.join(&f.path), std::fs::Permissions::from_mode(mode))
                    .unwrap();
            }
        }
    }

    #[test]
    fn no_drift_after_a_render() {
        let dir = tmp();
        let c = contract_of(vec![
            owned("a.txt", "one\n", Mode::Regular),
            seed("s.md", "# s\n"),
            external("m.lock"),
        ]);
        rendered(dir.path(), &c);
        assert_eq!(
            check(&c, dir.path()).unwrap(),
            Checked {
                drift: vec![],
                checked: 1
            }
        );
    }

    #[test]
    fn crlf_files_are_clean_where_tolerated_and_drift_where_not() {
        let dir = tmp();
        let c = contract_of(vec![owned("a.txt", "one\ntwo\n", Mode::Regular)]);
        rendered(dir.path(), &c);
        put(dir.path(), "a.txt", "one\r\ntwo\r\n");
        assert!(check_with(&c, dir.path(), true).unwrap().drift.is_empty());
        let strict = check_with(&c, dir.path(), false).unwrap();
        assert_eq!(strict.drift.len(), 1);
        assert_eq!(strict.drift[0].reason, Reason::Different);
    }

    #[test]
    fn a_real_edit_in_a_crlf_file_is_drift_with_a_plain_diff_and_a_note() {
        let dir = tmp();
        let c = contract_of(vec![owned("a.txt", "one\ntwo\nthree\n", Mode::Regular)]);
        rendered(dir.path(), &c);
        put(dir.path(), "a.txt", "one\r\nTWO\r\nthree\r\n");
        let d = &check_with(&c, dir.path(), true).unwrap().drift[0];
        assert!(d.diff.starts_with("    (CRLF line endings read as LF)\n"));
        assert_eq!(d.diff.matches("two").count(), 1);
        assert_eq!(d.diff.matches("TWO").count(), 1);
        assert!(!d.diff.contains("one"));
        let lf = check_with(&c, dir.path(), false).unwrap();
        assert!(!lf.drift[0].diff.contains("CRLF line endings"));
    }

    #[test]
    fn a_hand_edit_is_drift_with_a_diff() {
        let dir = tmp();
        let c = contract_of(vec![owned("a.txt", "one\n", Mode::Regular)]);
        rendered(dir.path(), &c);
        put(dir.path(), "a.txt", "edited\n");
        assert_eq!(
            check(&c, dir.path()).unwrap().drift,
            [Drift {
                path: "a.txt".into(),
                reason: Reason::Different,
                diff: "    line 1 on disk:  edited\n    line 1 rendered: one".into()
            }]
        );
    }

    #[test]
    fn a_stale_file_is_drift() {
        let dir = tmp();
        rendered(
            dir.path(),
            &contract_of(vec![owned("a.txt", "one\n", Mode::Regular)]),
        );
        let newer = contract_of(vec![owned("a.txt", "two\n", Mode::Regular)]);
        assert_eq!(check(&newer, dir.path()).unwrap().drift.len(), 1);
    }

    #[test]
    fn a_missing_file_is_drift() {
        let c = contract_of(vec![owned("a.txt", "one\n", Mode::Regular)]);
        assert_eq!(
            check(&c, tmp().path()).unwrap().drift,
            [Drift {
                path: "a.txt".into(),
                reason: Reason::Missing,
                diff: String::new()
            }]
        );
    }

    #[test]
    fn seed_and_external_files_are_skipped() {
        let c = contract_of(vec![seed("s.md", "x\n"), external("m.lock")]);
        assert_eq!(
            check(&c, tmp().path()).unwrap(),
            Checked {
                drift: vec![],
                checked: 0
            }
        );
    }

    #[test]
    fn check_writes_nothing_not_even_the_tool_folder() {
        let dir = tmp();
        check(
            &contract_of(vec![owned("a.txt", "one\n", Mode::Regular)]),
            dir.path(),
        )
        .unwrap();
        assert!(!dir.path().join(".pkl-gen").exists());
        assert!(!dir.path().join("a.txt").exists());
    }

    #[test]
    fn check_uses_the_text_with_version_comments_so_a_rendered_repo_is_clean() {
        let dir = tmp();
        let sha = "3d3c42e5aac5ba805825da76410c181273ba90b1";
        let mut c = contract_of(vec![owned(
            workflow_path!("x.yml"),
            &format!("steps:\n  - uses: actions/checkout@{sha}\n"),
            Mode::Regular,
        )]);
        c.pins = vec![Pin {
            action: "actions/checkout".into(),
            sha: sha.into(),
            version: "v7.0.1".into(),
        }];
        put(
            dir.path(),
            workflow_path!("x.yml"),
            &format!("steps:\n  - uses: actions/checkout@{sha} # v7.0.1\n"),
        );
        assert_eq!(check(&c, dir.path()).unwrap().drift, []);
        put(
            dir.path(),
            workflow_path!("x.yml"),
            &format!("steps:\n  - uses: actions/checkout@{sha}\n"),
        );
        assert_eq!(check(&c, dir.path()).unwrap().drift.len(), 1);
    }

    #[test]
    fn a_missing_exec_bit_is_drift_and_so_is_an_exec_bit_the_contract_does_not_ask_for() {
        let dir = tmp();
        rendered(
            dir.path(),
            &contract_of(vec![owned("run.sh", "#!/bin/sh\n", Mode::Regular)]),
        );
        let wants_exec = contract_of(vec![owned("run.sh", "#!/bin/sh\n", Mode::Executable)]);
        assert_eq!(
            check(&wants_exec, dir.path()).unwrap().drift,
            [Drift {
                path: "run.sh".into(),
                reason: Reason::Mode,
                diff: "    expected executable, found not executable".into()
            }]
        );
        rendered(dir.path(), &wants_exec);
        assert_eq!(check(&wants_exec, dir.path()).unwrap().drift, []);
        let plain = contract_of(vec![owned("run.sh", "#!/bin/sh\n", Mode::Regular)]);
        assert_eq!(
            check(&plain, dir.path()).unwrap().drift,
            [Drift {
                path: "run.sh".into(),
                reason: Reason::Mode,
                diff: "    expected not executable, found executable".into()
            }]
        );
    }

    #[test]
    fn any_exec_bit_counts_as_executable() {
        let dir = tmp();
        put(dir.path(), "run.sh", "x\n");
        std::fs::set_permissions(
            dir.path().join("run.sh"),
            std::fs::Permissions::from_mode(0o610),
        )
        .unwrap();
        let wants_exec = contract_of(vec![owned("run.sh", "x\n", Mode::Executable)]);
        assert_eq!(check(&wants_exec, dir.path()).unwrap().drift, []);
    }

    #[test]
    fn a_path_that_escapes_the_repository_is_an_error() {
        let c = contract_of(vec![owned("../x", "x\n", Mode::Regular)]);
        assert_eq!(
            check(&c, tmp().path()).unwrap_err().to_string(),
            "../x: escapes the repository"
        );
    }

    #[test]
    fn a_workflow_with_an_unknown_pin_is_an_error_naming_the_file() {
        let sha = "3d3c42e5aac5ba805825da76410c181273ba90b1";
        let c = contract_of(vec![owned(
            workflow_path!("x.yml"),
            &format!("steps:\n  - uses: a/b@{sha}\n"),
            Mode::Regular,
        )]);
        let err = check(&c, tmp().path()).unwrap_err().to_string();
        assert!(
            err.starts_with(".github/workflows/x.yml: line 2: no version known"),
            "{err}"
        );
    }

    #[test]
    fn an_error_keeps_the_cause_it_has_as_its_source() {
        use std::error::Error as _;
        let path = CheckError::Path(PathError::Escapes {
            path: "..".to_owned(),
        });
        assert_eq!(path.source().unwrap().to_string(), path.to_string());
        let content = CheckError::Content(ContractError::ListedTwice {
            path: "bad".to_owned(),
        });
        assert_eq!(content.source().unwrap().to_string(), "bad: listed twice");
        let read = CheckError::Read {
            path: "a".to_owned(),
            source: std::io::Error::other("denied"),
        };
        assert_eq!(read.source().unwrap().to_string(), "denied");
        assert_eq!(read.to_string(), "a: denied");
        let mode = CheckError::Mode {
            path: "a".to_owned(),
            message: "no git".to_owned(),
        };
        assert!(mode.source().is_none());
        assert_eq!(mode.to_string(), "a: no git");
    }
}
