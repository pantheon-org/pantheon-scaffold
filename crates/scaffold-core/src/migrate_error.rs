//! Why `migrate` could not read a repository or plan its move.

use crate::contract::ContractError;
use crate::paths::PathError;
use crate::renovate_move::RENDERED;

/// Why `migrate` failed. The message is the one the runner prints.
#[derive(Debug)]
pub enum MigrateError {
    /// A folder or one of its entries could not be listed.
    Walk {
        name: String,
        source: std::io::Error,
    },
    Path(PathError),
    Contract(ContractError),
    /// A file to keep or move cannot be read.
    Unreadable {
        path: String,
        source: std::io::Error,
    },
    NotUtf8Preset {
        path: String,
    },
    TooManyPresets {
        base: String,
    },
    NotText {
        path: String,
    },
    /// The Renovate configuration is not JSON5.
    Json5 {
        line: usize,
        what: String,
    },
    /// An error in the file `path`.
    In {
        path: String,
        source: Box<MigrateError>,
    },
    /// The render with the Preset does not carry over a part of the old file.
    MissingPart {
        preset: String,
        old: String,
        missing: String,
    },
}

impl MigrateError {
    pub(crate) fn walk(name: &impl std::fmt::Display, source: std::io::Error) -> Self {
        Self::Walk {
            name: name.to_string(),
            source,
        }
    }

    pub(crate) fn within(self, path: &str) -> Self {
        Self::In {
            path: path.to_owned(),
            source: Box::new(self),
        }
    }
}

impl std::fmt::Display for MigrateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Walk { name, source } => write!(f, "{name}: {source}"),
            Self::Path(e) => e.fmt(f),
            Self::Contract(e) => e.fmt(f),
            Self::Unreadable { path, source } => write!(f, "{path} cannot be read: {source}"),
            Self::NotUtf8Preset { path } => {
                write!(f, "{path} cannot be kept as a Preset: it is not UTF-8 text")
            }
            Self::TooManyPresets { base } => {
                write!(f, "{base}: there are too many Presets with this name")
            }
            Self::NotText { path } => write!(f, "{path} is not UTF-8 text"),
            Self::Json5 { line, what } => write!(f, "not valid JSON5 at line {line}: {what}"),
            Self::In { path, source } => write!(f, "{path}: {source}"),
            Self::MissingPart {
                preset,
                old,
                missing,
            } => write!(
                f,
                "the Preset {preset} does not carry this part of {old} into {RENDERED}:\n{missing}"
            ),
        }
    }
}

impl std::error::Error for MigrateError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Walk { source, .. } | Self::Unreadable { source, .. } => Some(source),
            Self::Path(e) => Some(e),
            Self::Contract(e) => Some(e),
            Self::In { source, .. } => Some(source.as_ref()),
            Self::NotUtf8Preset { .. }
            | Self::TooManyPresets { .. }
            | Self::NotText { .. }
            | Self::Json5 { .. }
            | Self::MissingPart { .. } => None,
        }
    }
}

impl From<PathError> for MigrateError {
    fn from(e: PathError) -> Self {
        Self::Path(e)
    }
}

impl From<ContractError> for MigrateError {
    fn from(e: ContractError) -> Self {
        Self::Contract(e)
    }
}

/// Why the choices of `--keep` and `--overwrite` do not fit the drifted files.
#[derive(Debug)]
pub enum ChoiceError {
    NotDrifted {
        flag: &'static str,
        path: String,
        drifted: Vec<String>,
    },
    Both {
        path: String,
    },
}

impl std::fmt::Display for ChoiceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotDrifted {
                flag,
                path,
                drifted,
            } => {
                let listed = if drifted.is_empty() {
                    "none".to_owned()
                } else {
                    drifted.join(", ")
                };
                write!(
                    f,
                    "{flag} {path}: that file has not drifted from the Builtins, so there is nothing to choose; the drifted files are: {listed}"
                )
            }
            Self::Both { path } => write!(f, "{path} is named by both --keep and --overwrite"),
        }
    }
}

impl std::error::Error for ChoiceError {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    #[test]
    fn a_wrapped_error_is_the_source() {
        let read = MigrateError::Unreadable {
            path: "a".into(),
            source: std::io::Error::other("boom"),
        };
        assert_eq!(read.to_string(), "a cannot be read: boom");
        assert_eq!(read.source().unwrap().to_string(), "boom");
        let within = read.within("b");
        assert_eq!(within.to_string(), "b: a cannot be read: boom");
        assert_eq!(
            within.source().unwrap().to_string(),
            "a cannot be read: boom"
        );
    }
}
