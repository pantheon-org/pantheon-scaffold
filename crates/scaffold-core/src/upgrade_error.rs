//! Why an upgrade, or one of the things it reaches outside the repository for, failed.

use std::path::PathBuf;

use crate::checksums::ChecksumError;
use crate::config_name::RenamedConfig;
use crate::contract::ContractError;
use crate::http::HttpError;
use crate::layout::FindError;
use crate::lock::LockError;
use crate::manifest::ManifestError;
use crate::path_moves::MoveError;
use crate::pins::PinError;
use crate::semver::NotAVersion;

/// How to stop mise locking a platform the runner is not built for.
const LIMIT_PLATFORMS: &str = "Limit the platforms in .mise.toml: [settings] lockfile_platforms = [\"linux-x64\", \"linux-arm64\", \"macos-arm64\"] (and \"windows-x64\" with options.windows)";

/// Why one of the calls [`crate::upgrade::Deps`] makes failed.
#[derive(Debug)]
pub enum DepsError {
    /// The release could not be fetched.
    Fetch(HttpError),
    /// `gh` could not be run.
    Gh(std::io::Error),
    /// `gh attestation verify` refused the file.
    Attestation { code: i32, said: String },
    /// There is no command to run.
    NoCommand,
    /// The program could not be started.
    Start(std::io::Error),
    /// The config cannot be evaluated, or its contract is not one this runner understands.
    Contract(Box<ContractError>),
}

impl std::fmt::Display for DepsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Fetch(e) => e.fmt(f),
            Self::Gh(e) => write!(f, "could not run gh: {e}"),
            Self::Attestation { code, said } if said.is_empty() => {
                write!(f, "gh attestation verify exited {code}")
            }
            Self::Attestation { said, .. } => f.write_str(said),
            Self::NoCommand => f.write_str("no command to run"),
            Self::Start(e) => e.fmt(f),
            Self::Contract(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for DepsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Fetch(e) => Some(e),
            Self::Gh(e) | Self::Start(e) => Some(e),
            Self::Contract(e) => Some(e.as_ref()),
            Self::Attestation { .. } | Self::NoCommand => None,
        }
    }
}

/// Why a `mise` step of an upgrade did not work.
#[derive(Debug)]
pub enum MiseError {
    /// The step ran and exited with another code than 0.
    Failed { step: &'static str, code: i32 },
    /// The step could not be run.
    Start {
        step: &'static str,
        source: DepsError,
    },
}

impl std::fmt::Display for MiseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Failed { step, code } => write!(f, "mise {step} failed (exit {code})"),
            Self::Start { step, source } => {
                write!(f, "mise {step} could not be started ({source})")
            }
        }
    }
}

impl std::error::Error for MiseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Failed { .. } => None,
            Self::Start { source, .. } => Some(source),
        }
    }
}

/// Why an upgrade failed. The message is the one the runner prints.
#[derive(Debug)]
pub enum UpgradeError {
    NotAVersion {
        requested: String,
    },
    AlreadyAt {
        version: String,
    },
    Older {
        to: String,
        from: String,
    },
    /// A file of the repository could not be read or written.
    File {
        name: String,
        source: std::io::Error,
    },
    PresetUnreadable {
        name: String,
        source: std::io::Error,
    },
    /// A file that may have to be put back cannot be read.
    Backup {
        path: PathBuf,
        source: std::io::Error,
    },
    Fetch {
        url: String,
        source: DepsError,
    },
    TempFolder(std::io::Error),
    WriteChecksums {
        path: PathBuf,
        source: std::io::Error,
    },
    Attestation {
        url: String,
        source: DepsError,
    },
    Checksum(ChecksumError),
    Pin(PinError),
    Lock(LockError),
    Manifest(ManifestError),
    Move(MoveError),
    OldName(RenamedConfig),
    Config(FindError),
    Version(NotAVersion),
    /// The config does not evaluate with the new package.
    Evaluate {
        config: String,
        version: String,
        source: DepsError,
    },
    /// A `mise` step failed before the render, and the files were put back.
    Mise(MiseError),
    /// The lock after the render failed.
    RenderedLock(MiseError),
    /// `mise lock` recorded the wrong runner, and the files were put back.
    WrongRunner {
        problems: Vec<String>,
    },
    /// `mise lock` recorded the wrong runner after the render.
    RenderedWrongRunner {
        problems: Vec<String>,
    },
    Render(DepsError),
    /// The upgrade failed, and some files could not be put back.
    NotPutBack {
        cause: Box<UpgradeError>,
        failures: Vec<String>,
    },
}

impl std::fmt::Display for UpgradeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAVersion { requested } => {
                let quoted = serde_json::to_string(requested).expect("a string serialises");
                write!(f, "{quoted} is not a version")
            }
            Self::AlreadyAt { version } => write!(f, "already at {version}"),
            Self::Older { to, from } => write!(
                f,
                "{to} is older than {from}, which is pinned now (use --force to go back)"
            ),
            Self::File { name, source } => write!(f, "{name}: {source}"),
            Self::PresetUnreadable { name, source } => {
                write!(f, "{name} could not be read: {source}")
            }
            Self::Backup { path, source } => write!(
                f,
                "{} could not be read, so nothing was changed: {source}",
                path.display()
            ),
            Self::Fetch { url, source } => write!(f, "could not fetch {url}: {source}"),
            Self::TempFolder(e) => write!(f, "could not make a temporary folder: {e}"),
            Self::WriteChecksums { path, source } => {
                write!(f, "could not write {}: {source}", path.display())
            }
            Self::Attestation { url, source } => {
                write!(f, "attestation check failed for {url}: {source}")
            }
            Self::Checksum(e) => e.fmt(f),
            Self::Pin(e) => e.fmt(f),
            Self::Lock(e) => e.fmt(f),
            Self::Manifest(e) => e.fmt(f),
            Self::Move(e) => e.fmt(f),
            Self::OldName(e) => e.fmt(f),
            Self::Config(e) => e.fmt(f),
            Self::Version(e) => e.fmt(f),
            Self::Evaluate {
                config,
                version,
                source,
            } => write!(
                f,
                "{config} does not evaluate with {version}, so nothing was changed:\n{}",
                source.to_string().trim_end()
            ),
            Self::Mise(e) => write!(f, "{e}, the pins and the lock file were put back"),
            Self::RenderedLock(e) => write!(
                f,
                "the upgrade is rendered, but {e}, so mise.lock may miss a tool: run `mise lock` and commit mise.lock"
            ),
            Self::WrongRunner { problems } => write!(
                f,
                "mise lock recorded the wrong runner for some platforms, so the pins and the lock file were put back:\n  {}\n{LIMIT_PLATFORMS}",
                problems.join("\n  ")
            ),
            Self::RenderedWrongRunner { problems } => write!(
                f,
                "the upgrade is rendered, but mise lock recorded the wrong runner for some platforms:\n  {}\n{LIMIT_PLATFORMS}",
                problems.join("\n  ")
            ),
            Self::Render(e) => write!(
                f,
                "the pins are updated, but the render could not be started ({e})"
            ),
            Self::NotPutBack { cause, failures } => {
                cause.fmt(f)?;
                for failure in failures {
                    write!(f, "; {failure}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for UpgradeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::File { source, .. }
            | Self::PresetUnreadable { source, .. }
            | Self::Backup { source, .. }
            | Self::WriteChecksums { source, .. }
            | Self::TempFolder(source) => Some(source),
            Self::Fetch { source, .. }
            | Self::Attestation { source, .. }
            | Self::Evaluate { source, .. }
            | Self::Render(source) => Some(source),
            Self::Checksum(e) => Some(e),
            Self::Pin(e) => Some(e),
            Self::Lock(e) => Some(e),
            Self::Manifest(e) => Some(e),
            Self::Move(e) => Some(e),
            Self::OldName(e) => Some(e),
            Self::Config(e) => Some(e),
            Self::Version(e) => Some(e),
            Self::Mise(e) | Self::RenderedLock(e) => Some(e),
            Self::NotPutBack { cause, .. } => Some(cause.as_ref()),
            Self::NotAVersion { .. }
            | Self::AlreadyAt { .. }
            | Self::Older { .. }
            | Self::WrongRunner { .. }
            | Self::RenderedWrongRunner { .. } => None,
        }
    }
}

impl From<PinError> for UpgradeError {
    fn from(e: PinError) -> Self {
        Self::Pin(e)
    }
}

impl From<LockError> for UpgradeError {
    fn from(e: LockError) -> Self {
        Self::Lock(e)
    }
}

impl From<ManifestError> for UpgradeError {
    fn from(e: ManifestError) -> Self {
        Self::Manifest(e)
    }
}

impl From<MoveError> for UpgradeError {
    fn from(e: MoveError) -> Self {
        Self::Move(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    fn io() -> std::io::Error {
        std::io::Error::other("boom")
    }

    #[test]
    fn a_wrapped_error_is_the_source() {
        let file = UpgradeError::File {
            name: "a".into(),
            source: io(),
        };
        assert_eq!(file.to_string(), "a: boom");
        assert_eq!(file.source().unwrap().to_string(), "boom");
        let render = UpgradeError::Render(DepsError::Start(io()));
        assert_eq!(
            render.source().unwrap().source().unwrap().to_string(),
            "boom"
        );
        let put_back = UpgradeError::NotPutBack {
            cause: Box::new(file),
            failures: vec!["one".into(), "two".into()],
        };
        assert_eq!(put_back.to_string(), "a: boom; one; two");
        assert_eq!(put_back.source().unwrap().to_string(), "a: boom");
        let mise = UpgradeError::Mise(MiseError::Start {
            step: "lock",
            source: DepsError::Gh(io()),
        });
        assert_eq!(
            mise.to_string(),
            "mise lock could not be started (could not run gh: boom), the pins and the lock file were put back"
        );
        assert!(mise.source().unwrap().source().is_some());
    }
}
