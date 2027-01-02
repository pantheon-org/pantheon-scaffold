//! The Preset files a configuration applies (docs/presets-design.md): reading and hashing the listed ones, finding the files in
//! `presets/` or `.scaffold/presets/` that nothing applies, and noticing a Preset that changed since the last render. A Preset is an input of the render,
//! never an output, so the runner reads these files and never writes or deletes them. Paths are relative to the directory of the
//! config file.

use std::collections::BTreeMap;
use std::path::Path;

use crate::manifest::sha256;

/// Why the Presets of a repository could not be used.
#[derive(Debug)]
#[non_exhaustive]
pub enum PresetError {
    /// A listed Preset file is not there.
    Missing { path: String, config: String },
    /// A listed Preset file could not be read as text.
    Read {
        path: String,
        source: std::io::Error,
    },
    /// The root holds both Presets directories.
    TwoDirectories,
}

impl std::fmt::Display for PresetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing { path, config } => write!(
                f,
                "preset {path} is listed by {config} but the file does not exist"
            ),
            Self::Read { path, source } => {
                write!(f, "preset {path} could not be read: {source}")
            }
            Self::TwoDirectories => f.write_str(
                "presets/ and .scaffold/presets/ are both Presets directories: keep the Presets in .scaffold/presets/ and delete presets/",
            ),
        }
    }
}

impl std::error::Error for PresetError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read { source, .. } => Some(source),
            Self::Missing { .. } | Self::TwoDirectories => None,
        }
    }
}

/// The hash of every listed Preset, by path. A listed file that is not there, or cannot be read as text, is an error naming the
/// config that listed it.
///
/// # Errors
/// Returns an error when a listed Preset file does not exist or cannot be read as UTF-8 text.
pub fn read_listed(
    config_dir: &Path,
    config_name: &str,
    listed: &[String],
) -> Result<BTreeMap<String, String>, PresetError> {
    let mut hashes = BTreeMap::new();
    for path in listed {
        let full = config_dir.join(path);
        if !full.is_file() {
            return Err(PresetError::Missing {
                path: path.clone(),
                config: config_name.to_owned(),
            });
        }
        let text = std::fs::read_to_string(&full).map_err(|source| PresetError::Read {
            path: path.clone(),
            source,
        })?;
        hashes.insert(path.clone(), sha256(&text));
    }
    Ok(hashes)
}

/// The folders a Preset may live in, relative to the config's directory: `presets/`, and `.scaffold/presets/` for a config at the
/// root (ADR-0062). For `.scaffold/config.pkl`, `presets/` is `.scaffold/presets/` itself.
pub const DIRECTORIES: [&str; 2] = ["presets", ".scaffold/presets"];

/// Every `.pkl` file under the Presets directories, sorted, as paths relative to the config directory.
pub fn files(config_dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for directory in DIRECTORIES {
        collect(config_dir, directory, &mut found);
    }
    found.sort();
    found
}

/// Refuses a repository root that holds both `presets/` and `.scaffold/presets/`: the Presets have one home, and two would leave it
/// unclear which one a config means.
///
/// # Errors
/// Returns an error naming both directories when both are present in `root`.
pub fn refuse_two_directories(root: &Path) -> Result<(), PresetError> {
    if DIRECTORIES.iter().all(|d| root.join(d).is_dir()) {
        return Err(PresetError::TwoDirectories);
    }
    Ok(())
}

/// The `.pkl` files under the Presets directories that are not in `listed`, sorted, as paths relative to the config directory.
pub fn unused(config_dir: &Path, listed: &[String]) -> Vec<String> {
    let mut found = files(config_dir);
    found.retain(|path| !listed.contains(path));
    found
}

fn collect(config_dir: &Path, relative: &str, found: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(config_dir.join(relative)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{relative}/{name}");
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            collect(config_dir, &path, found);
        } else if kind.is_file() && name.ends_with(".pkl") {
            found.push(path);
        }
    }
}

/// The listed Presets whose hash differs from the one the last render recorded. A Preset the manifest does not record is not
/// reported: nothing is known about it yet, and the next render records it.
pub fn changed(
    recorded: &BTreeMap<String, String>,
    current: &BTreeMap<String, String>,
) -> Vec<String> {
    current
        .iter()
        .filter(|(path, hash)| recorded.get(*path).is_some_and(|before| before != *hash))
        .map(|(path, _)| path.clone())
        .collect()
}

/// One line per built-in job a Preset replaced whole (`Workflow.replaceJob`), for `check` to print, so a replaced job reads as
/// intended rather than as drift (#576). In contract order, then in the order the Preset replaced them.
#[must_use]
pub fn replaced_jobs(contract: &crate::contract::Contract) -> Vec<String> {
    contract
        .files
        .iter()
        .flat_map(|file| {
            file.replaced_jobs
                .iter()
                .map(move |job| format!("replaced   {job} in {} by a Preset", file.path))
        })
        .collect()
}

/// One line per job a Preset added (`Workflow.addJob`), for `check` to print, so an added job reads as the Preset's own rather than
/// as a Builtin's (#773). In contract order, then in the order the Preset added them.
#[must_use]
pub fn added_jobs(contract: &crate::contract::Contract) -> Vec<String> {
    contract
        .files
        .iter()
        .flat_map(|file| {
            file.added_jobs
                .iter()
                .map(move |job| format!("added     {job} in {} by a Preset", file.path))
        })
        .collect()
}

/// One line per built-in job a Preset removed (`Workflow.removeJob`), for `check` to print, so a missing job reads as intended
/// rather than as drift (#774). In contract order, then in the order the Preset removed them.
#[must_use]
pub fn removed_jobs(contract: &crate::contract::Contract) -> Vec<String> {
    contract
        .files
        .iter()
        .flat_map(|file| {
            file.removed_jobs
                .iter()
                .map(move |job| format!("removed    {job} in {} by a Preset", file.path))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::workflow_path;

    use super::*;
    use crate::testutil::put;

    fn dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    fn listed(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|p| (*p).to_owned()).collect()
    }

    #[test]
    fn check_names_each_job_a_preset_replaced_with_its_file() {
        let c = crate::contract::parse_contract(&serde_json::json!({
            "schemaVersion": 4,
            "files": [
                {"path": workflow_path!("ci-rust.yml"), "class": "owned", "mode": "0644", "content": "x", "replacedJobs": ["build-test", "lint"]},
                {"path": workflow_path!("scan-zizmor.yml"), "class": "owned", "mode": "0644", "content": "x"}
            ],
            "pins": [],
            "escapeHatch": {"uses": 0, "constructs": 0}
        }))
        .unwrap();
        assert_eq!(
            replaced_jobs(&c),
            vec![
                "replaced   build-test in .github/workflows/ci-rust.yml by a Preset",
                "replaced   lint in .github/workflows/ci-rust.yml by a Preset",
            ]
        );
    }

    #[test]
    fn check_names_each_job_a_preset_added_with_its_file_in_order() {
        let c = crate::contract::parse_contract(&serde_json::json!({
            "schemaVersion": 4,
            "files": [
                {"path": workflow_path!("ci-rust.yml"), "class": "owned", "mode": "0644", "content": "x", "addedJobs": ["extra", "docs"]},
                {"path": workflow_path!("scan-zizmor.yml"), "class": "owned", "mode": "0644", "content": "x", "addedJobs": []},
                {"path": workflow_path!("ci-testing.yml"), "class": "owned", "mode": "0644", "content": "x", "addedJobs": ["more"]}
            ],
            "pins": [],
            "escapeHatch": {"uses": 0, "constructs": 0}
        }))
        .unwrap();
        assert_eq!(
            added_jobs(&c),
            vec![
                "added     extra in .github/workflows/ci-rust.yml by a Preset",
                "added     docs in .github/workflows/ci-rust.yml by a Preset",
                "added     more in .github/workflows/ci-testing.yml by a Preset",
            ]
        );
    }

    #[test]
    fn check_names_no_added_job_when_no_preset_added_one() {
        let c = crate::contract::parse_contract(&serde_json::json!({
            "schemaVersion": 4,
            "files": [
                {"path": workflow_path!("ci-rust.yml"), "class": "owned", "mode": "0644", "content": "x", "replacedJobs": ["build-test"]}
            ],
            "pins": [],
            "escapeHatch": {"uses": 0, "constructs": 0}
        }))
        .unwrap();
        assert!(added_jobs(&c).is_empty());
    }

    #[test]
    fn check_names_each_job_a_preset_removed_with_its_file_in_order() {
        let c = crate::contract::parse_contract(&serde_json::json!({
            "schemaVersion": 4,
            "files": [
                {"path": workflow_path!("ci-testing.yml"), "class": "owned", "mode": "0644", "content": "x", "removedJobs": ["inline-scripts", "scaffold-check"]},
                {"path": workflow_path!("scan-zizmor.yml"), "class": "owned", "mode": "0644", "content": "x", "removedJobs": []},
                {"path": workflow_path!("scan-analysis.yml"), "class": "owned", "mode": "0644", "content": "x", "removedJobs": ["agnix"]}
            ],
            "pins": [],
            "escapeHatch": {"uses": 0, "constructs": 0}
        }))
        .unwrap();
        assert_eq!(
            removed_jobs(&c),
            vec![
                "removed    inline-scripts in .github/workflows/ci-testing.yml by a Preset",
                "removed    scaffold-check in .github/workflows/ci-testing.yml by a Preset",
                "removed    agnix in .github/workflows/scan-analysis.yml by a Preset",
            ]
        );
    }

    #[test]
    fn check_names_no_removed_job_when_no_preset_removed_one() {
        let c = crate::contract::parse_contract(&serde_json::json!({
            "schemaVersion": 4,
            "files": [
                {"path": workflow_path!("ci-rust.yml"), "class": "owned", "mode": "0644", "content": "x", "addedJobs": ["extra"]}
            ],
            "pins": [],
            "escapeHatch": {"uses": 0, "constructs": 0}
        }))
        .unwrap();
        assert!(removed_jobs(&c).is_empty());
    }

    #[test]
    fn a_listed_preset_is_hashed_by_its_text() {
        let d = dir();
        put(d.path(), "presets/ci.pkl", "function f() = 1\n");
        let hashes = read_listed(d.path(), "scaffold.pkl", &listed(&["presets/ci.pkl"])).unwrap();
        assert_eq!(hashes.len(), 1);
        assert_eq!(hashes["presets/ci.pkl"], sha256("function f() = 1\n"));
    }

    #[test]
    fn no_listed_presets_is_an_empty_map() {
        assert!(
            read_listed(dir().path(), "scaffold.pkl", &[])
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_missing_preset_names_the_file_and_the_config_that_listed_it() {
        let d = dir();
        assert_eq!(
            read_listed(d.path(), "conf.pkl", &listed(&["presets/gone.pkl"]))
                .unwrap_err()
                .to_string(),
            "preset presets/gone.pkl is listed by conf.pkl but the file does not exist"
        );
    }

    #[test]
    fn a_directory_where_a_preset_should_be_is_missing_not_unreadable() {
        let d = dir();
        std::fs::create_dir_all(d.path().join("presets/ci.pkl")).unwrap();
        let message = read_listed(d.path(), "p.pkl", &listed(&["presets/ci.pkl"]))
            .unwrap_err()
            .to_string();
        assert!(
            message.ends_with("but the file does not exist"),
            "{message}"
        );
    }

    #[test]
    fn a_preset_that_is_not_text_is_an_error_naming_it() {
        let d = dir();
        std::fs::create_dir_all(d.path().join("presets")).unwrap();
        std::fs::write(d.path().join("presets/ci.pkl"), [0xff, 0xfe, 0x00]).unwrap();
        let message = read_listed(d.path(), "p.pkl", &listed(&["presets/ci.pkl"]))
            .unwrap_err()
            .to_string();
        assert!(
            message.starts_with("preset presets/ci.pkl could not be read: "),
            "{message}"
        );
    }

    #[test]
    fn the_first_missing_preset_in_the_list_order_is_the_one_reported() {
        let d = dir();
        put(d.path(), "presets/b.pkl", "x");
        let message = read_listed(
            d.path(),
            "p.pkl",
            &listed(&["presets/a.pkl", "presets/b.pkl", "presets/c.pkl"]),
        )
        .unwrap_err()
        .to_string();
        assert!(message.contains("presets/a.pkl"), "{message}");
    }

    #[test]
    fn unused_finds_pkl_files_under_presets_that_nothing_lists_sorted() {
        let d = dir();
        put(d.path(), "presets/used.pkl", "x");
        put(d.path(), "presets/zebra.pkl", "x");
        put(d.path(), "presets/deep/er/apple.pkl", "x");
        put(d.path(), "presets/notes.md", "x");
        put(d.path(), "other/outside.pkl", "x");
        assert_eq!(
            unused(d.path(), &listed(&["presets/used.pkl"])),
            ["presets/deep/er/apple.pkl", "presets/zebra.pkl"]
        );
    }

    #[test]
    fn files_lists_every_pkl_under_presets_sorted_whether_or_not_it_is_listed() {
        let d = dir();
        put(d.path(), "presets/zebra.pkl", "x");
        put(d.path(), "presets/deep/apple.pkl", "x");
        put(d.path(), "presets/notes.md", "x");
        assert_eq!(
            files(d.path()),
            ["presets/deep/apple.pkl", "presets/zebra.pkl"]
        );
        assert!(files(dir().path()).is_empty());
    }

    #[test]
    fn unused_is_empty_without_a_presets_directory_or_when_everything_is_listed() {
        let d = dir();
        assert!(unused(d.path(), &[]).is_empty());
        put(d.path(), "presets/a.pkl", "x");
        assert!(unused(d.path(), &listed(&["presets/a.pkl"])).is_empty());
    }

    #[test]
    fn files_and_unused_cover_scaffold_presets_beside_a_root_config() {
        let d = dir();
        put(d.path(), ".scaffold/presets/ci.pkl", "x");
        put(d.path(), ".scaffold/presets/deep/more.pkl", "x");
        assert_eq!(
            files(d.path()),
            [
                ".scaffold/presets/ci.pkl",
                ".scaffold/presets/deep/more.pkl"
            ]
        );
        assert_eq!(
            unused(d.path(), &listed(&[".scaffold/presets/ci.pkl"])),
            [".scaffold/presets/deep/more.pkl"]
        );
    }

    #[test]
    fn a_config_in_scaffold_finds_its_presets_as_presets() {
        let root = dir();
        put(root.path(), ".scaffold/presets/ci.pkl", "x");
        let config_dir = root.path().join(".scaffold");
        assert_eq!(files(&config_dir), ["presets/ci.pkl"]);
    }

    #[test]
    fn a_root_with_both_presets_directories_is_refused_naming_both() {
        let d = dir();
        put(d.path(), "presets/a.pkl", "x");
        std::fs::create_dir_all(d.path().join(".scaffold/presets")).unwrap();
        let error = refuse_two_directories(d.path()).unwrap_err();
        assert!(matches!(error, PresetError::TwoDirectories), "{error:?}");
        assert_eq!(
            error.to_string(),
            "presets/ and .scaffold/presets/ are both Presets directories: keep the Presets in .scaffold/presets/ and delete presets/"
        );
    }

    #[test]
    fn a_root_with_one_presets_directory_or_none_is_let_through() {
        for present in [&["presets/a.pkl"][..], &[".scaffold/presets/a.pkl"], &[]] {
            let d = dir();
            for path in present {
                put(d.path(), path, "x");
            }
            assert!(refuse_two_directories(d.path()).is_ok(), "{present:?}");
        }
    }

    #[test]
    fn a_file_named_presets_is_not_a_presets_directory() {
        let d = dir();
        put(d.path(), "presets", "not a folder");
        std::fs::create_dir_all(d.path().join(".scaffold/presets")).unwrap();
        assert!(refuse_two_directories(d.path()).is_ok());
    }

    #[test]
    fn a_directory_named_like_a_pkl_file_is_not_a_preset() {
        let d = dir();
        std::fs::create_dir_all(d.path().join("presets/odd.pkl")).unwrap();
        assert!(unused(d.path(), &[]).is_empty());
    }

    fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn changed_reports_a_recorded_preset_whose_hash_differs() {
        let recorded = map(&[("presets/a.pkl", "1"), ("presets/b.pkl", "2")]);
        let current = map(&[("presets/a.pkl", "1"), ("presets/b.pkl", "9")]);
        assert_eq!(changed(&recorded, &current), ["presets/b.pkl"]);
    }

    #[test]
    fn changed_says_nothing_of_a_preset_the_manifest_does_not_record_or_one_no_longer_listed() {
        let recorded = map(&[("presets/gone.pkl", "1")]);
        let current = map(&[("presets/new.pkl", "2")]);
        assert!(changed(&recorded, &current).is_empty());
        assert!(changed(&BTreeMap::new(), &current).is_empty());
    }

    #[test]
    fn an_error_keeps_the_cause_it_has_as_its_source() {
        use std::error::Error as _;
        let read = PresetError::Read {
            path: "a.pkl".to_owned(),
            source: std::io::Error::other("denied"),
        };
        assert_eq!(read.source().unwrap().to_string(), "denied");
        assert_eq!(read.to_string(), "preset a.pkl could not be read: denied");
        assert!(PresetError::TwoDirectories.source().is_none());
    }
}
