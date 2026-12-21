//! How a repository releases today, read by `migrate` so the release-please files it seeds continue that line (#535): the latest
//! release tag, the version in `package.json`, `Cargo.toml` or `pyproject.toml`, and a `release-type` set in an existing
//! release-please workflow or `release-please-config.json`. `migrate` writes what it chose into `scaffold.pkl` as
//! `seedReleaseVersion` and `seedReleaseType`, and the release-please Builtin seeds from those. `doctor` uses the same reads to
//! warn when the manifest is older than the latest release tag.
//!
//! Nothing is guessed: a release type is used only when the repository sets one, and the report says what was found, what was
//! chosen and why.

use std::cmp::Ordering;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::equality::parse_yaml;
use crate::guard::git;
use crate::semver::{compare_semver, parse_semver};

/// The seeded manifest, and the release-please config the seeded release type goes into.
pub const MANIFEST: &str = ".release-please-manifest.json";
pub const CONFIG: &str = "release-please-config.json";

/// The version files read, in this order; the first that holds a version is used.
const VERSION_FILES: [&str; 3] = ["package.json", "Cargo.toml", "pyproject.toml"];
/// The same files, as the report names them.
const VERSION_FILES_NAMED: &str = "package.json, Cargo.toml or pyproject.toml";

/// A value found in the repository and where it was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub value: String,
    pub source: String,
}

/// What the repository says about how it releases.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    /// The highest tag that is a semantic version (`v1.2.2` or `1.2.2`): the value is the version, the source the tag.
    pub tag: Option<Found>,
    /// The version of the first version file that has one: the value is the version, the source the file.
    pub version_file: Option<Found>,
    /// A version file whose version is not a semantic version, so it is not used: the value is what it holds.
    pub unusable_version: Option<Found>,
    /// A `release-type` set in `release-please-config.json` or in a release-please step of a workflow.
    pub release_type: Option<Found>,
    /// The repository already has its own manifest or config, which a seed never replaces.
    pub manifest_exists: bool,
    pub config_exists: bool,
}

/// What `migrate` seeds, and the report lines that say why.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seed {
    /// `seedReleaseVersion`, or `None` for the package's `0.0.0`.
    pub version: Option<String>,
    /// `seedReleaseType`, or `None` for the package's `simple`.
    pub release_type: Option<String>,
    /// One line each, without the class column.
    pub report: Vec<String>,
}

/// Reads the release tags, the version files and any configured release type of the repository at `root`. A root that is not a
/// git repository, or has no tags, has no tag.
#[must_use]
pub fn detect(root: &Path) -> History {
    let (version_file, unusable_version) = version_files(root);
    History {
        tag: latest_tag(root),
        version_file,
        unusable_version,
        release_type: configured_type(root).or_else(|| workflow_type(root)),
        manifest_exists: root.join(MANIFEST).exists(),
        config_exists: root.join(CONFIG).exists(),
    }
}

impl History {
    /// The version and release type to seed, and the report lines that say what was found and why each was chosen.
    #[must_use]
    pub fn seed(&self) -> Seed {
        let mut report = Vec::new();
        let version = self.seed_version(&mut report);
        let release_type = self.seed_type(&mut report);
        Seed {
            version,
            release_type,
            report,
        }
    }

    fn seed_version(&self, report: &mut Vec<String>) -> Option<String> {
        if self.manifest_exists {
            report.push(match &self.tag {
                Some(tag) => format!(
                    "{MANIFEST} is the repository's own and is kept; the latest release tag is {}",
                    tag.source
                ),
                None => format!("{MANIFEST} is the repository's own and is kept"),
            });
            return None;
        }
        let chosen = match (&self.tag, &self.version_file) {
            (Some(tag), file) => {
                report.push(format!(
                    "{MANIFEST} starts at {}: the latest release tag is {}",
                    tag.value, tag.source
                ));
                if let Some(file) = file.as_ref().filter(|f| f.value != tag.value) {
                    report.push(format!(
                        "{} holds {}, which is not the latest release tag; release-please continues from the tag",
                        file.source, file.value
                    ));
                }
                Some(tag.value.clone())
            }
            (None, Some(file)) => {
                report.push(format!(
                    "{MANIFEST} starts at {}: there is no release tag, and {} holds {}",
                    file.value, file.source, file.value
                ));
                Some(file.value.clone())
            }
            (None, None) => {
                report.push(format!(
                    "{MANIFEST} starts at 0.0.0: there is no release tag and no version in {VERSION_FILES_NAMED}"
                ));
                None
            }
        };
        if let Some(unusable) = &self.unusable_version {
            report.push(format!(
                "{} holds {}, which is not a semantic version, so it is not used",
                unusable.source, unusable.value
            ));
        }
        chosen
    }

    fn seed_type(&self, report: &mut Vec<String>) -> Option<String> {
        if self.config_exists {
            report.push(format!("{CONFIG} is the repository's own and is kept"));
            return None;
        }
        match &self.release_type {
            Some(found) => {
                report.push(format!(
                    "{CONFIG} gets release-type {}: it is set in {}",
                    found.value, found.source
                ));
                Some(found.value.clone())
            }
            None => {
                report.push(format!(
                    "{CONFIG} gets release-type simple: no release-please workflow or config sets one; after --write the file is the repository's to change"
                ));
                None
            }
        }
    }
}

/// The `doctor` warning for a manifest whose version is older than the latest release tag: release-please would propose a
/// version that already exists.
#[must_use]
pub fn warnings(root: &Path) -> Vec<String> {
    let (Some(tag), Some(current)) = (latest_tag(root), manifest_version(root)) else {
        return Vec::new();
    };
    if compare_semver(&current, &tag.value) != Ok(Ordering::Less) {
        return Vec::new();
    }
    vec![format!(
        "{MANIFEST} is at {current}, older than the latest release tag {}, so release-please would propose versions that already exist. Fix: set \".\" to \"{}\" in {MANIFEST} (docs/migrate.md#the-release-history)",
        tag.source, tag.value
    )]
}

/// The highest tag that reads as a semantic version, with or without a leading `v`.
fn latest_tag(root: &Path) -> Option<Found> {
    let listed = git(root, &["tag", "--list"])?;
    listed
        .lines()
        .map(str::trim)
        .filter(|tag| parse_semver(tag).is_some())
        .max_by(|a, b| compare_semver(a, b).unwrap_or(Ordering::Equal))
        .map(|tag| Found {
            value: tag.trim_start_matches('v').to_owned(),
            source: tag.to_owned(),
        })
}

/// The `"."` version of the repository's manifest, when it has one that reads.
fn manifest_version(root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(root.join(MANIFEST)).ok()?;
    let manifest: Value = serde_json::from_str(&text).ok()?;
    manifest.get(".")?.as_str().map(str::to_owned)
}

/// The first version file with a semantic version, and the first one whose version is not one.
fn version_files(root: &Path) -> (Option<Found>, Option<Found>) {
    let mut unusable = None;
    for file in VERSION_FILES {
        let Some(value) = read_version(root, file) else {
            continue;
        };
        let found = Found {
            source: file.to_owned(),
            value,
        };
        if is_plain_semver(&found.value) {
            return (Some(found), unusable);
        }
        unusable.get_or_insert(found);
    }
    (None, unusable)
}

/// A semantic version without the leading `v` that tags may carry: what a manifest holds.
fn is_plain_semver(text: &str) -> bool {
    !text.starts_with('v') && parse_semver(text).is_some()
}

fn read_version(root: &Path, file: &str) -> Option<String> {
    let text = std::fs::read_to_string(root.join(file)).ok()?;
    match file {
        "package.json" => serde_json::from_str::<Value>(&text)
            .ok()?
            .get("version")?
            .as_str()
            .map(str::to_owned),
        "Cargo.toml" => toml_version(&text, &["package", "workspace.package"]),
        _ => toml_version(&text, &["project", "tool.poetry"]),
    }
}

/// The `version = "..."` line of the first of `sections` that has one. A line-based read: the version files hold it as a plain
/// string, and a dependency's `version` sits in another section or inside a table value, which this does not read.
fn toml_version(text: &str, sections: &[&str]) -> Option<String> {
    static HEADER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\s*\[(\[?)\s*([^\[\]]+?)\s*\]\]?\s*(?:#.*)?$").expect("valid")
    });
    static VERSION: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"^\s*version\s*=\s*"([^"]*)""#).expect("valid"));
    let mut section = String::new();
    for line in text.lines() {
        if let Some(header) = HEADER.captures(line) {
            section = if header[1].is_empty() {
                header[2].to_owned()
            } else {
                String::new()
            };
        } else if sections.contains(&section.as_str())
            && let Some(version) = VERSION.captures(line)
        {
            return Some(version[1].to_owned());
        }
    }
    None
}

/// The `release-type` of `release-please-config.json`: the root package's own, or the one set for every package.
fn configured_type(root: &Path) -> Option<Found> {
    let text = std::fs::read_to_string(root.join(CONFIG)).ok()?;
    let config: Value = serde_json::from_str(&text).ok()?;
    config
        .pointer("/packages/./release-type")
        .or_else(|| config.get("release-type"))
        .and_then(Value::as_str)
        .filter(|value| is_type_name(value))
        .map(|value| Found {
            value: value.to_owned(),
            source: CONFIG.to_owned(),
        })
}

/// The `release-type` given to a release-please step of a workflow, in file name order.
fn workflow_type(root: &Path) -> Option<Found> {
    let dir = root.join(".github/workflows");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|item| item.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".yml") || name.ends_with(".yaml"))
        .collect();
    names.sort();
    names.into_iter().find_map(|name| {
        let text = std::fs::read_to_string(dir.join(&name)).ok()?;
        let workflow = parse_yaml(&text).ok()?;
        step_release_type(&workflow).map(|value| Found {
            value,
            source: format!(".github/workflows/{name}"),
        })
    })
}

fn step_release_type(workflow: &Value) -> Option<String> {
    workflow
        .get("jobs")?
        .as_object()?
        .values()
        .filter_map(|job| job.get("steps")?.as_array())
        .flatten()
        .filter(|step| {
            step.get("uses")
                .and_then(Value::as_str)
                .is_some_and(|uses| uses.contains("release-please-action"))
        })
        .find_map(|step| step.pointer("/with/release-type")?.as_str())
        .filter(|value| is_type_name(value))
        .map(str::to_owned)
}

/// A release type `seedReleaseType` accepts, so an expression such as `${{ inputs.kind }}` is not taken for one.
fn is_type_name(text: &str) -> bool {
    static NAME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9-]*$").expect("valid"));
    NAME.is_match(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{git as run_git, git_repo, put};

    fn found(value: &str, source: &str) -> Option<Found> {
        Some(Found {
            value: value.to_owned(),
            source: source.to_owned(),
        })
    }

    const NODE_WORKFLOW: &str = "name: release-please\non:\n  push:\n    branches: [main]\njobs:\n  release-please:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: googleapis/release-please-action@v4\n        with:\n          release-type: node\n          token: ${{ secrets.GITHUB_TOKEN }}\n";

    #[test]
    fn the_latest_tag_the_version_file_and_an_inline_release_type_are_found() {
        let repo = git_repo(&[
            (
                "package.json",
                "{\"name\": \"x\", \"version\": \"1.2.2\"}\n",
            ),
            (".github/workflows/release-please.yml", NODE_WORKFLOW),
        ]);
        for tag in [
            "v1.0.0",
            "v1.2.2",
            "v1.10.0-rc.1",
            "not-a-version",
            "v1.2.0",
        ] {
            run_git(&repo.root, &["tag", tag]);
        }
        let history = detect(&repo.root);
        assert_eq!(history.tag, found("1.10.0-rc.1", "v1.10.0-rc.1"));
        assert_eq!(history.version_file, found("1.2.2", "package.json"));
        assert_eq!(
            history.release_type,
            found("node", ".github/workflows/release-please.yml")
        );
        assert!(!history.manifest_exists && !history.config_exists);
    }

    #[test]
    fn the_config_release_type_wins_over_a_workflow_and_a_package_entry_counts() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            ".github/workflows/release-please.yml",
            NODE_WORKFLOW,
        );
        put(
            dir.path(),
            CONFIG,
            "{\"packages\": {\".\": {\"release-type\": \"python\"}}}\n",
        );
        assert_eq!(detect(dir.path()).release_type, found("python", CONFIG));
        put(dir.path(), CONFIG, "{\"release-type\": \"rust\"}\n");
        let history = detect(dir.path());
        assert_eq!(history.release_type, found("rust", CONFIG));
        assert!(history.config_exists);
    }

    #[test]
    fn a_workflow_step_that_is_not_release_please_or_is_not_yaml_gives_no_release_type() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            ".github/workflows/other.yml",
            "jobs:\n  a:\n    steps:\n      - uses: actions/setup-node@v4\n        with:\n          release-type: node\n",
        );
        put(dir.path(), ".github/workflows/broken.yaml", "jobs: [\n");
        put(
            dir.path(),
            ".github/workflows/expression.yml",
            "jobs:\n  a:\n    steps:\n      - uses: googleapis/release-please-action@v4\n        with:\n          release-type: ${{ inputs.kind }}\n",
        );
        let history = detect(dir.path());
        assert_eq!(history.release_type, None);
        assert_eq!(history.tag, None, "not a git repository");
    }

    #[test]
    fn the_version_comes_from_cargo_or_pyproject_sections_and_not_from_a_dependency() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            "Cargo.toml",
            "[workspace]\nmembers = [\"a\"]\n\n[workspace.dependencies]\nserde = { version = \"1.0.0\" }\nregex = \"9.9.9\"\n\n[workspace.package]\nversion = \"0.4.1\"\n",
        );
        assert_eq!(
            detect(dir.path()).version_file,
            found("0.4.1", "Cargo.toml")
        );
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            "pyproject.toml",
            "[tool.poetry]\nname = \"x\"\nversion = \"2.0.1\"\n",
        );
        assert_eq!(
            detect(dir.path()).version_file,
            found("2.0.1", "pyproject.toml")
        );
    }

    #[test]
    fn a_version_that_is_not_semver_is_kept_aside_and_a_later_file_is_read() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            "package.json",
            "{\"version\": \"0.1.0.dev0\"}\n",
        );
        put(
            dir.path(),
            "Cargo.toml",
            "[package]\nname = \"x\"\nversion = \"0.3.0\"\n",
        );
        let history = detect(dir.path());
        assert_eq!(history.version_file, found("0.3.0", "Cargo.toml"));
        assert_eq!(
            history.unusable_version,
            found("0.1.0.dev0", "package.json")
        );
    }

    #[test]
    fn the_tag_is_seeded_before_the_version_file_and_a_disagreement_is_reported() {
        let seed = History {
            tag: found("1.2.2", "v1.2.2"),
            version_file: found("1.3.0", "package.json"),
            release_type: found("node", ".github/workflows/release-please.yml"),
            ..History::default()
        }
        .seed();
        assert_eq!(seed.version.as_deref(), Some("1.2.2"));
        assert_eq!(seed.release_type.as_deref(), Some("node"));
        assert_eq!(
            seed.report,
            vec![
                ".release-please-manifest.json starts at 1.2.2: the latest release tag is v1.2.2",
                "package.json holds 1.3.0, which is not the latest release tag; release-please continues from the tag",
                "release-please-config.json gets release-type node: it is set in .github/workflows/release-please.yml",
            ]
        );
    }

    #[test]
    fn without_a_tag_the_version_file_is_seeded() {
        let seed = History {
            version_file: found("0.3.0", "Cargo.toml"),
            ..History::default()
        }
        .seed();
        assert_eq!(seed.version.as_deref(), Some("0.3.0"));
        assert_eq!(
            seed.report[0],
            ".release-please-manifest.json starts at 0.3.0: there is no release tag, and Cargo.toml holds 0.3.0"
        );
    }

    #[test]
    fn when_nothing_is_found_it_says_so_and_seeds_the_package_defaults() {
        let seed = History {
            unusable_version: found("0.1.0.dev0", "pyproject.toml"),
            ..History::default()
        }
        .seed();
        assert_eq!(seed.version, None);
        assert_eq!(seed.release_type, None);
        assert_eq!(
            seed.report,
            vec![
                ".release-please-manifest.json starts at 0.0.0: there is no release tag and no version in package.json, Cargo.toml or pyproject.toml",
                "pyproject.toml holds 0.1.0.dev0, which is not a semantic version, so it is not used",
                "release-please-config.json gets release-type simple: no release-please workflow or config sets one; after --write the file is the repository's to change",
            ]
        );
    }

    #[test]
    fn a_file_the_repository_already_has_is_kept_and_nothing_is_seeded_into_it() {
        let seed = History {
            tag: found("1.2.2", "v1.2.2"),
            release_type: found("node", CONFIG),
            manifest_exists: true,
            config_exists: true,
            ..History::default()
        }
        .seed();
        assert_eq!(seed.version, None);
        assert_eq!(seed.release_type, None);
        assert_eq!(
            seed.report,
            vec![
                ".release-please-manifest.json is the repository's own and is kept; the latest release tag is v1.2.2",
                "release-please-config.json is the repository's own and is kept",
            ]
        );
    }

    #[test]
    fn doctor_warns_when_the_manifest_is_older_than_the_latest_tag() {
        let repo = git_repo(&[(MANIFEST, "{\".\": \"0.0.0\"}\n")]);
        assert!(
            warnings(&repo.root).is_empty(),
            "no tag, nothing to compare"
        );
        run_git(&repo.root, &["tag", "v1.2.2"]);
        assert_eq!(
            warnings(&repo.root),
            vec![
                ".release-please-manifest.json is at 0.0.0, older than the latest release tag v1.2.2, so release-please would propose versions that already exist. Fix: set \".\" to \"1.2.2\" in .release-please-manifest.json (docs/migrate.md#the-release-history)".to_owned()
            ]
        );
        put(&repo.root, MANIFEST, "{\".\": \"1.2.2\"}\n");
        assert!(warnings(&repo.root).is_empty());
        put(&repo.root, MANIFEST, "{\".\": \"1.3.0\"}\n");
        assert!(
            warnings(&repo.root).is_empty(),
            "ahead of the tag is a release in progress"
        );
    }

    #[test]
    fn doctor_says_nothing_without_a_readable_manifest() {
        let repo = git_repo(&[("README.md", "r\n")]);
        run_git(&repo.root, &["tag", "v1.2.2"]);
        assert!(warnings(&repo.root).is_empty());
        put(&repo.root, MANIFEST, "not json\n");
        assert!(warnings(&repo.root).is_empty());
    }
}
