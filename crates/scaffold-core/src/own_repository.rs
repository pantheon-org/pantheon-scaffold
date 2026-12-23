//! Whether a repository is the package's own, which the `.scaffold` layout leaves alone
//! ([ADR-0064](../../../docs/adr/0064-leave-the-packages-own-repository-out-of-the-scaffold-layout.md)): its config amends a
//! `Config.pkl` that lies inside the same repository root, in a folder that holds a `PklProject`. Every other repository is a
//! consumer, including a test repository that amends a copy of the package from outside its own root.

use std::path::{Path, PathBuf};

/// True when the config at `config` amends a `Config.pkl` inside `root`, beside a `PklProject`.
///
/// A config that cannot be read, has no `amends` line, or amends a `package://` URI is a consumer's.
#[must_use]
pub fn is_package_repository(root: &Path, config: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(config) else {
        return false;
    };
    let Some(target) = amends_target(&text) else {
        return false;
    };
    let Some(amended) = local_path(config, target) else {
        return false;
    };
    let (Ok(amended), Ok(root)) = (amended.canonicalize(), root.canonicalize()) else {
        return false;
    };
    amended.starts_with(&root)
        && amended
            .parent()
            .is_some_and(|folder| folder.join("PklProject").is_file())
}

/// The quoted target of the first `amends "..."` line, if any.
fn amends_target(text: &str) -> Option<&str> {
    text.lines().find_map(|line| {
        line.trim_start()
            .strip_prefix("amends \"")
            .and_then(|rest| rest.split_once('"'))
            .map(|(target, _)| target)
    })
}

/// The file an `amends` target names on disk, resolved against the config's folder; `None` for a package URI or another scheme.
fn local_path(config: &Path, target: &str) -> Option<PathBuf> {
    if let Some(path) = target.strip_prefix("file://") {
        return Some(PathBuf::from(path));
    }
    if target.contains("://") {
        return None;
    }
    let folder = config.parent().unwrap_or_else(|| Path::new("."));
    Some(folder.join(target))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::put;

    /// A repository shaped like this one: the package in `pkl/`, with its `PklProject`, and a config at the root amending it.
    fn package_repository(config: &str, amends: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "pkl/PklProject", "amends \"pkl:Project\"\n");
        put(dir.path(), "pkl/Config.pkl", "x = 1\n");
        put(dir.path(), config, &format!("amends \"{amends}\"\n"));
        dir
    }

    #[test]
    fn a_config_amending_the_package_inside_its_own_root_is_the_package_repository() {
        let dir = package_repository("scaffold.pkl", "pkl/Config.pkl");
        assert!(is_package_repository(
            dir.path(),
            &dir.path().join("scaffold.pkl")
        ));
    }

    #[test]
    fn the_rule_follows_the_pklproject_not_the_folder_name() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            "packages/PklProject",
            "amends \"pkl:Project\"\n",
        );
        put(dir.path(), "packages/Config.pkl", "x = 1\n");
        put(
            dir.path(),
            ".scaffold/config.pkl",
            "// a comment first\namends \"../packages/Config.pkl\"\n",
        );
        assert!(is_package_repository(
            dir.path(),
            &dir.path().join(".scaffold/config.pkl")
        ));
    }

    #[test]
    fn a_file_uri_inside_the_root_counts_too() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "pkl/PklProject", "amends \"pkl:Project\"\n");
        put(dir.path(), "pkl/Config.pkl", "x = 1\n");
        let uri = format!("file://{}/pkl/Config.pkl", dir.path().display());
        put(dir.path(), "scaffold.pkl", &format!("amends \"{uri}\"\n"));
        assert!(is_package_repository(
            dir.path(),
            &dir.path().join("scaffold.pkl")
        ));
    }

    #[test]
    fn a_repository_amending_a_package_outside_its_root_is_a_consumer() {
        let package = package_repository("unused.pkl", "pkl/Config.pkl");
        let consumer = tempfile::tempdir().unwrap();
        let target = package.path().join("pkl/Config.pkl");
        put(
            consumer.path(),
            "scaffold.pkl",
            &format!("amends \"{}\"\n", target.display()),
        );
        assert!(!is_package_repository(
            consumer.path(),
            &consumer.path().join("scaffold.pkl")
        ));
    }

    #[test]
    fn a_published_package_is_a_consumer() {
        let dir = package_repository(
            "scaffold.pkl",
            "package://github.com/pantheon-org/pantheon-scaffold/releases/download/v0.9.0/pantheon-scaffold@0.9.0#/Config.pkl",
        );
        assert!(!is_package_repository(
            dir.path(),
            &dir.path().join("scaffold.pkl")
        ));
    }

    #[test]
    fn a_config_inside_the_root_without_a_pklproject_beside_it_is_a_consumer() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "pkl/Config.pkl", "x = 1\n");
        put(dir.path(), "scaffold.pkl", "amends \"pkl/Config.pkl\"\n");
        assert!(!is_package_repository(
            dir.path(),
            &dir.path().join("scaffold.pkl")
        ));
    }

    #[test]
    fn a_missing_config_or_one_with_no_amends_line_is_a_consumer() {
        let dir = package_repository("scaffold.pkl", "pkl/Config.pkl");
        assert!(!is_package_repository(
            dir.path(),
            &dir.path().join("absent.pkl")
        ));
        put(dir.path(), "plain.pkl", "x = 1\n");
        assert!(!is_package_repository(
            dir.path(),
            &dir.path().join("plain.pkl")
        ));
    }

    #[test]
    fn an_amends_target_that_does_not_exist_is_a_consumer() {
        let dir = package_repository("scaffold.pkl", "pkl/Gone.pkl");
        assert!(!is_package_repository(
            dir.path(),
            &dir.path().join("scaffold.pkl")
        ));
    }
}
