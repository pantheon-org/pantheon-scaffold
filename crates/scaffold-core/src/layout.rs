//! Where a repository keeps its scaffold config ([ADR-0062](../../../docs/adr/0062-keep-a-consumers-scaffold-files-under-scaffold-and-move-them-on-render.md)):
//! `scaffold.pkl`, `.scaffold.pkl` or `.scaffold/config.pkl`, in the repository root. Exactly one may exist.

use std::fmt;
use std::path::Path;

use crate::config_name::{RenamedConfig, refuse_old_name_in_root};

/// The places a config may live, relative to the root, in the order they are reported.
pub const CONFIG_PATHS: [&str; 3] = ["scaffold.pkl", ".scaffold.pkl", ".scaffold/config.pkl"];

/// Why no single config was found in a root.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FindError {
    /// None of the three places holds a file.
    Missing,
    /// More than one place holds a file, named in [`CONFIG_PATHS`] order.
    Several(Vec<&'static str>),
    /// Only the config's pre-0.2.0 name is there.
    Renamed(RenamedConfig),
}

impl fmt::Display for FindError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => write!(
                f,
                "there is no scaffold config here (scaffold.pkl, .scaffold.pkl or .scaffold/config.pkl)"
            ),
            Self::Several(found) => write!(
                f,
                "{} are all scaffold configs: keep one and delete the others",
                listed(found)
            ),
            Self::Renamed(cause) => cause.fmt(f),
        }
    }
}

impl std::error::Error for FindError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Renamed(cause) => Some(cause),
            Self::Missing | Self::Several(_) => None,
        }
    }
}

/// The one config in `root`, as a path relative to it.
///
/// # Errors
/// Returns [`FindError::Missing`] when no place holds a file, [`FindError::Several`] when more than one does, and
/// [`FindError::Renamed`] when the root holds only `pantheon.pkl`.
pub fn find_config(root: &Path) -> Result<&'static str, FindError> {
    let found = present(root);
    match found.as_slice() {
        [one] => Ok(one),
        [] => {
            refuse_old_name_in_root(root).map_err(FindError::Renamed)?;
            Err(FindError::Missing)
        }
        _ => Err(FindError::Several(found)),
    }
}

/// Every place in `root` that holds a config file, in [`CONFIG_PATHS`] order.
pub fn present(root: &Path) -> Vec<&'static str> {
    CONFIG_PATHS
        .into_iter()
        .filter(|path| root.join(path).is_file())
        .collect()
}

/// `a`, `a and b`, `a, b and c`.
fn listed(names: &[&str]) -> String {
    match names.split_last() {
        Some((last, [])) => (*last).to_owned(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root_with(paths: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for path in paths {
            let full = dir.path().join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, "x").unwrap();
        }
        dir
    }

    #[test]
    fn each_place_is_found_when_it_is_the_only_one() {
        for path in CONFIG_PATHS {
            let dir = root_with(&[path]);
            assert_eq!(find_config(dir.path()), Ok(path), "{path}");
        }
    }

    #[test]
    fn an_empty_root_has_no_config() {
        let dir = root_with(&[]);
        assert_eq!(find_config(dir.path()), Err(FindError::Missing));
        assert_eq!(
            FindError::Missing.to_string(),
            "there is no scaffold config here (scaffold.pkl, .scaffold.pkl or .scaffold/config.pkl)"
        );
    }

    #[test]
    fn two_configs_are_an_error_naming_both() {
        let dir = root_with(&["scaffold.pkl", ".scaffold/config.pkl"]);
        let error = find_config(dir.path()).unwrap_err();
        assert_eq!(
            error,
            FindError::Several(vec!["scaffold.pkl", ".scaffold/config.pkl"])
        );
        assert_eq!(
            error.to_string(),
            "scaffold.pkl and .scaffold/config.pkl are all scaffold configs: keep one and delete the others"
        );
    }

    #[test]
    fn three_configs_are_named_in_order() {
        let dir = root_with(&[".scaffold/config.pkl", ".scaffold.pkl", "scaffold.pkl"]);
        assert_eq!(
            find_config(dir.path()).unwrap_err().to_string(),
            "scaffold.pkl, .scaffold.pkl and .scaffold/config.pkl are all scaffold configs: keep one and delete the others"
        );
    }

    #[test]
    fn a_directory_in_a_config_place_is_not_a_config() {
        let dir = root_with(&[".scaffold/config.pkl"]);
        std::fs::create_dir(dir.path().join("scaffold.pkl")).unwrap();
        assert_eq!(find_config(dir.path()), Ok(".scaffold/config.pkl"));
    }

    #[test]
    fn a_root_with_only_the_old_name_is_told_to_rename_it() {
        let dir = root_with(&["pantheon.pkl"]);
        let error = find_config(dir.path()).unwrap_err();
        assert!(
            error
                .to_string()
                .starts_with("pantheon.pkl was renamed to scaffold.pkl"),
            "{error}"
        );
    }

    #[test]
    fn the_old_name_beside_a_new_config_is_left_alone() {
        let dir = root_with(&["pantheon.pkl", ".scaffold.pkl"]);
        assert_eq!(find_config(dir.path()), Ok(".scaffold.pkl"));
    }

    #[test]
    fn only_a_renamed_config_has_a_source() {
        use std::error::Error as _;
        let renamed = find_config(root_with(&["pantheon.pkl"]).path()).unwrap_err();
        assert_eq!(renamed, FindError::Renamed(RenamedConfig));
        assert_eq!(renamed.source().unwrap().to_string(), renamed.to_string());
        assert!(FindError::Missing.source().is_none());
    }
}
