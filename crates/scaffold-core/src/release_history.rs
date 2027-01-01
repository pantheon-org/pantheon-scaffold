//! How a repository releases today, read by `migrate` so the release-please files it seeds continue that line (#535): the latest
//! release tag (a stable one before any pre-release), the version in `package.json`, `Cargo.toml` or `pyproject.toml`, and a `release-type` set in an existing
//! release-please workflow or `release-please-config.json`. `migrate` writes what it chose into `scaffold.pkl` as
//! `seedReleaseVersion` and `seedReleaseType`, and the release-please Builtin seeds from those. `doctor` uses the same reads to
//! warn when the manifest is older than the latest release tag.
//!
//! Nothing is guessed: a release type is used only when the repository sets one, and the report says what was found, what was
//! chosen and why.

use crate::paths::WORKFLOWS_DIR;
use crate::paths::WORKFLOWS_PREFIX;
use std::cmp::Ordering;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::equality::parse_yaml;
use crate::guard::git;
use crate::semver::{compare_semver, parse_semver};

/// The seeded manifest, and the release-please config the seeded release type goes into.
pub const MANIFEST: &str = ".github/release-please-manifest.json";
pub const CONFIG: &str = ".github/release-please-config.json";
/// Where the two are before `render` moves them (ADR-0074), and where a repository that keeps its own leaves them.
pub const ROOT_MANIFEST: &str = ".release-please-manifest.json";
pub const ROOT_CONFIG: &str = "release-please-config.json";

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
    /// The highest tag that is a stable semantic version (`v1.2.2` or `1.2.2`), or the highest pre-release when there is no
    /// stable one: the value is the version, the source the tag.
    pub tag: Option<Found>,
    /// The highest pre-release tag that is newer than the stable `tag`, and so is not used.
    pub skipped_pre_release: Option<String>,
    /// The version of the first version file that has one: the value is the version, the source the file.
    pub version_file: Option<Found>,
    /// A version file whose version is not a semantic version, so it is not used: the value is what it holds.
    pub unusable_version: Option<Found>,
    /// A `release-type` set in `release-please-config.json` or in a release-please step of a workflow.
    pub release_type: Option<Found>,
    /// The repository already has its own manifest or config, which a seed never replaces.
    /// The path of the manifest the repository has, when it has one.
    pub manifest: Option<&'static str>,
    /// The path of the release-please config the repository has, when it has one.
    pub config: Option<&'static str>,
    /// The section of the root `Cargo.toml` that holds a version, read on its own and not through `version_file`, which stops
    /// at a `package.json`.
    pub cargo_section: Option<CargoSection>,
    /// The root `package.json` holds a version, semantic or not.
    pub package_json_version: bool,
    /// The workflows that run on a tag push and are not release-please's own, in file name order.
    pub tag_workflows: Vec<String>,
    /// The changelog-fragment folders the repository has, in the order of [`FRAGMENT_DIRS`].
    pub fragment_dirs: Vec<String>,
}

/// The folders a changelog-fragment tool keeps (scriv and towncrier, changesets, changie, towncrier's older default).
pub const FRAGMENT_DIRS: [&str; 4] = ["changelog.d", ".changeset", ".changes", "newsfragments"];

/// The section of the root `Cargo.toml` whose `version` release-please would have to bump. `[package]` wins when both hold
/// one: the root is then a crate, which the `rust` type bumps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CargoSection {
    Package,
    WorkspacePackage,
}

/// How the release is made, as far as the release warnings care: `cargo-dist` (`binary`) seeds `rust` and owns a
/// tag-triggered `release.yml`; every other shape seeds `simple` and publishes the release from release-please.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseShape {
    Published,
    CargoDist,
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
    let (tag, skipped_pre_release) = release_tags(root);
    History {
        tag,
        skipped_pre_release,
        version_file,
        unusable_version,
        release_type: configured_type(root).or_else(|| workflow_type(root)),
        manifest: held(root, MANIFEST, ROOT_MANIFEST),
        config: held(root, CONFIG, ROOT_CONFIG),
        cargo_section: cargo_section(root),
        package_json_version: read_version(root, "package.json").is_some(),
        tag_workflows: tag_workflows(root),
        fragment_dirs: FRAGMENT_DIRS
            .iter()
            .filter(|dir| root.join(dir).is_dir())
            .map(|dir| (*dir).to_owned())
            .collect(),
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

    /// The `migrate` warnings for release behaviour the seeds would change, each with its fix: a `Cargo.toml` or
    /// `package.json` version that `simple` would not bump, a workflow that would create the release again, and a second tool that writes the changelog.
    /// Nothing is seeded to avoid them (docs/migrate.md, "The release history").
    #[must_use]
    pub fn release_warnings(&self, shape: ReleaseShape) -> Vec<String> {
        let mut lines = Vec::new();
        match shape {
            ReleaseShape::Published => {
                if self.seeds_simple() {
                    lines.extend(self.cargo_section.map(cargo_line));
                    if self.package_json_version {
                        lines.push(package_json_line(self.cargo_section));
                    }
                }
                lines.extend(self.tag_workflows.iter().map(|path| tag_line(path)));
            }
            ReleaseShape::CargoDist => {}
        }
        lines.extend(self.fragment_dirs.iter().map(|dir| fragment_line(dir)));
        lines
    }

    /// Whether `simple` is what the config gets: the repository has no config of its own and sets no type.
    fn seeds_simple(&self) -> bool {
        self.config.is_none() && self.release_type.is_none()
    }

    fn seed_version(&self, report: &mut Vec<String>) -> Option<String> {
        if let Some(held) = self.manifest {
            report.push(match &self.tag {
                Some(tag) => format!(
                    "{held} is the repository's own and is kept; the latest release tag is {}",
                    tag.source
                ),
                None => format!("{held} is the repository's own and is kept"),
            });
            return None;
        }
        let chosen = match (&self.tag, &self.version_file) {
            (Some(tag), file) => {
                report.push(format!(
                    "{MANIFEST} starts at {}: the latest release tag is {}",
                    tag.value, tag.source
                ));
                if let Some(skipped) = &self.skipped_pre_release {
                    report.push(format!(
                        "{skipped} is a newer pre-release tag, so it is not used"
                    ));
                }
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
        if let Some(held) = self.config {
            report.push(format!("{held} is the repository's own and is kept"));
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
    let (Some(tag), Some(current)) = (release_tags(root).0, manifest_version(root)) else {
        return Vec::new();
    };
    if compare_semver(&current, &tag.value) != Ok(Ordering::Less) {
        return Vec::new();
    }
    let manifest = held(root, MANIFEST, ROOT_MANIFEST).unwrap_or(MANIFEST);
    vec![format!(
        "{manifest} is at {current}, older than the latest release tag {}, so release-please would propose versions that already exist. Fix: set \".\" to \"{}\" in {manifest} (docs/migrate.md#the-release-history)",
        tag.source, tag.value
    )]
}

/// The one of the two places that holds the file, the consumer's `.github/` first.
fn held(root: &Path, moved: &'static str, at_root: &'static str) -> Option<&'static str> {
    [moved, at_root]
        .into_iter()
        .find(|path| root.join(path).exists())
}

const RELEASE_HISTORY_DOC: &str = "(docs/migrate.md#the-release-history)";

fn cargo_line(section: CargoSection) -> String {
    let (name, fix) = match section {
        CargoSection::Package => (
            "[package]",
            "set \"release-type\": \"rust\" for the \".\" package",
        ),
        CargoSection::WorkspacePackage => (
            "[workspace.package]",
            "add {\"type\": \"toml\", \"path\": \"Cargo.toml\", \"jsonpath\": \"$.workspace.package.version\"} to \"extra-files\" of the \".\" package",
        ),
    };
    format!(
        "{CONFIG} gets release-type simple, which does not bump the version in Cargo.toml {name}. Fix: after --write, {fix} {RELEASE_HISTORY_DOC}"
    )
}

/// A package has one release type: beside a crate the `Cargo.toml` line already names `rust`, so `package.json` is bumped as
/// an extra file instead.
fn package_json_line(cargo: Option<CargoSection>) -> String {
    let fix = match cargo {
        Some(CargoSection::Package) => {
            "add {\"type\": \"json\", \"path\": \"package.json\", \"jsonpath\": \"$.version\"} to \"extra-files\" of the \".\" package"
        }
        Some(CargoSection::WorkspacePackage) | None => {
            "set \"release-type\": \"node\" for the \".\" package, and seedReleaseType = \"node\" in the scaffold config so release-automerge accepts package.json"
        }
    };
    format!(
        "{CONFIG} gets release-type simple, which does not bump the version in package.json. Fix: after --write, {fix} {RELEASE_HISTORY_DOC}"
    )
}

fn tag_line(path: &str) -> String {
    format!(
        "{path} runs on a tag push, and release-please also creates the tag and a published GitHub release, so a step there that creates the release again fails. Fix: make it upload to the release release-please creates {RELEASE_HISTORY_DOC}"
    )
}

fn fragment_line(dir: &str) -> String {
    format!(
        "{dir}/ holds changelog fragments, and release-please also writes CHANGELOG.md from the commit messages. Fix: keep one: drop the fragment tool, or set \"skip-changelog\": true in {CONFIG} after --write {RELEASE_HISTORY_DOC}"
    )
}

/// The section of the root `Cargo.toml` that holds a version, `[package]` first.
fn cargo_section(root: &Path) -> Option<CargoSection> {
    let text = std::fs::read_to_string(root.join("Cargo.toml")).ok()?;
    if toml_version(&text, &["package"]).is_some() {
        Some(CargoSection::Package)
    } else if toml_version(&text, &["workspace.package"]).is_some() {
        Some(CargoSection::WorkspacePackage)
    } else {
        None
    }
}

/// The workflows under `.github/workflows/` that parse, in file name order, with their paths.
fn workflows(root: &Path) -> Vec<(String, Value)> {
    let dir = root.join(WORKFLOWS_DIR);
    let Ok(items) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = items
        .filter_map(Result::ok)
        .map(|item| item.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".yml") || name.ends_with(".yaml"))
        .collect();
    names.sort();
    names
        .into_iter()
        .filter_map(|name| {
            let text = std::fs::read_to_string(dir.join(&name)).ok()?;
            let workflow = parse_yaml(&text).ok()?;
            Some((format!("{WORKFLOWS_PREFIX}{name}"), workflow))
        })
        .collect()
}

/// The workflows that run on a tag push (`on.push.tags`, whatever its value) and have no release-please step.
fn tag_workflows(root: &Path) -> Vec<String> {
    workflows(root)
        .into_iter()
        .filter(|(_, workflow)| {
            workflow
                .pointer("/on/push")
                .and_then(Value::as_object)
                .is_some_and(|push| push.contains_key("tags"))
                && release_please_steps(workflow).next().is_none()
        })
        .map(|(path, _)| path)
        .collect()
}

/// The latest release tag, and the pre-release tag passed over for it. Tags read as semantic versions, with or without a
/// leading `v`. A stable tag wins over any pre-release; with none, the highest pre-release is the latest.
fn release_tags(root: &Path) -> (Option<Found>, Option<String>) {
    let Some(listed) = git(root, &["tag", "--list"]) else {
        return (None, None);
    };
    let (pre_releases, stable): (Vec<&str>, Vec<&str>) = listed
        .lines()
        .map(str::trim)
        .filter(|tag| parse_semver(tag).is_some())
        .partition(|tag| parse_semver(tag).is_some_and(|version| !version.pre.is_empty()));
    let highest = |tags: &[&str]| {
        tags.iter()
            .copied()
            .max_by(|a, b| compare_semver(a, b).unwrap_or(Ordering::Equal))
            .map(str::to_owned)
    };
    let pre_release = highest(&pre_releases);
    let (chosen, skipped) = match highest(&stable) {
        Some(tag) => {
            let newer =
                pre_release.filter(|pre| compare_semver(pre, &tag) == Ok(Ordering::Greater));
            (Some(tag), newer)
        }
        None => (pre_release, None),
    };
    let found = chosen.map(|tag| Found {
        value: tag.trim_start_matches('v').to_owned(),
        source: tag,
    });
    (found, skipped)
}

/// The `"."` version of the repository's manifest, when it has one that reads.
fn manifest_version(root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(root.join(held(root, MANIFEST, ROOT_MANIFEST)?)).ok()?;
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
    let path = held(root, CONFIG, ROOT_CONFIG)?;
    let text = std::fs::read_to_string(root.join(path)).ok()?;
    let config: Value = serde_json::from_str(&text).ok()?;
    config
        .pointer("/packages/./release-type")
        .or_else(|| config.get("release-type"))
        .and_then(Value::as_str)
        .filter(|value| is_type_name(value))
        .map(|value| Found {
            value: value.to_owned(),
            source: path.to_owned(),
        })
}

/// The `release-type` given to a release-please step of a workflow, in file name order.
fn workflow_type(root: &Path) -> Option<Found> {
    workflows(root).into_iter().find_map(|(source, workflow)| {
        step_release_type(&workflow).map(|value| Found { value, source })
    })
}

fn step_release_type(workflow: &Value) -> Option<String> {
    release_please_steps(workflow)
        .find_map(|step| step.pointer("/with/release-type")?.as_str())
        .filter(|value| is_type_name(value))
        .map(str::to_owned)
}

/// The steps of every job that use the release-please action.
fn release_please_steps(workflow: &Value) -> impl Iterator<Item = &Value> {
    workflow
        .get("jobs")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(serde_json::Map::values)
        .filter_map(|job| job.get("steps")?.as_array())
        .flatten()
        .filter(|step| {
            step.get("uses")
                .and_then(Value::as_str)
                .is_some_and(|uses| uses.contains("release-please-action"))
        })
}

/// A release type `seedReleaseType` accepts, so an expression such as `${{ inputs.kind }}` is not taken for one.
fn is_type_name(text: &str) -> bool {
    static NAME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9-]*$").expect("valid"));
    NAME.is_match(text)
}

#[cfg(test)]
mod tests {
    use crate::workflow_path;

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
            (workflow_path!("release-please.yml"), NODE_WORKFLOW),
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
        assert_eq!(history.tag, found("1.2.2", "v1.2.2"));
        assert_eq!(history.version_file, found("1.2.2", "package.json"));
        assert_eq!(
            history.release_type,
            found("node", workflow_path!("release-please.yml"))
        );
        assert!(history.manifest.is_none() && history.config.is_none());
    }

    #[test]
    fn the_config_release_type_wins_over_a_workflow_and_a_package_entry_counts() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            workflow_path!("release-please.yml"),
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
        assert_eq!(history.config, Some(CONFIG));
    }

    #[test]
    fn a_workflow_step_that_is_not_release_please_or_is_not_yaml_gives_no_release_type() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            workflow_path!("other.yml"),
            "jobs:\n  a:\n    steps:\n      - uses: actions/setup-node@v4\n        with:\n          release-type: node\n",
        );
        put(dir.path(), ".github/workflows/broken.yaml", "jobs: [\n");
        put(
            dir.path(),
            workflow_path!("expression.yml"),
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
            release_type: found("node", workflow_path!("release-please.yml")),
            ..History::default()
        }
        .seed();
        assert_eq!(seed.version.as_deref(), Some("1.2.2"));
        assert_eq!(seed.release_type.as_deref(), Some("node"));
        assert_eq!(
            seed.report,
            vec![
                ".github/release-please-manifest.json starts at 1.2.2: the latest release tag is v1.2.2",
                "package.json holds 1.3.0, which is not the latest release tag; release-please continues from the tag",
                ".github/release-please-config.json gets release-type node: it is set in .github/workflows/release-please.yml",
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
            ".github/release-please-manifest.json starts at 0.3.0: there is no release tag, and Cargo.toml holds 0.3.0"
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
                ".github/release-please-manifest.json starts at 0.0.0: there is no release tag and no version in package.json, Cargo.toml or pyproject.toml",
                "pyproject.toml holds 0.1.0.dev0, which is not a semantic version, so it is not used",
                ".github/release-please-config.json gets release-type simple: no release-please workflow or config sets one; after --write the file is the repository's to change",
            ]
        );
    }

    #[test]
    fn a_file_the_repository_already_has_is_kept_and_nothing_is_seeded_into_it() {
        let seed = History {
            tag: found("1.2.2", "v1.2.2"),
            release_type: found("node", CONFIG),
            manifest: Some(ROOT_MANIFEST),
            config: Some(ROOT_CONFIG),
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
    fn a_stable_tag_is_seeded_over_a_newer_pre_release_which_is_named() {
        let repo = git_repo(&[("README.md", "r\n")]);
        for tag in ["v0.16.1-rc.1", "v0.16.1", "v0.16.2-rc.1", "v0.16.2-rc.2"] {
            run_git(&repo.root, &["tag", tag]);
        }
        let history = detect(&repo.root);
        assert_eq!(history.tag, found("0.16.1", "v0.16.1"));
        assert_eq!(history.skipped_pre_release.as_deref(), Some("v0.16.2-rc.2"));
        let seed = history.seed();
        assert_eq!(seed.version.as_deref(), Some("0.16.1"));
        assert_eq!(
            seed.report[..2],
            [
                ".github/release-please-manifest.json starts at 0.16.1: the latest release tag is v0.16.1",
                "v0.16.2-rc.2 is a newer pre-release tag, so it is not used",
            ]
        );
    }

    #[test]
    fn a_pre_release_older_than_the_stable_tag_is_not_named() {
        let repo = git_repo(&[("README.md", "r\n")]);
        for tag in ["v1.0.0-rc.1", "v1.0.0"] {
            run_git(&repo.root, &["tag", tag]);
        }
        let history = detect(&repo.root);
        assert_eq!(history.tag, found("1.0.0", "v1.0.0"));
        assert_eq!(history.skipped_pre_release, None);
    }

    #[test]
    fn with_only_pre_release_tags_the_highest_is_used() {
        let repo = git_repo(&[("README.md", "r\n")]);
        for tag in ["v1.0.0-rc.2", "v1.0.0-rc.1"] {
            run_git(&repo.root, &["tag", tag]);
        }
        let history = detect(&repo.root);
        assert_eq!(history.tag, found("1.0.0-rc.2", "v1.0.0-rc.2"));
        assert_eq!(history.skipped_pre_release, None);
    }

    #[test]
    fn doctor_does_not_count_a_pre_release_when_a_stable_tag_exists() {
        let repo = git_repo(&[(MANIFEST, "{\".\": \"0.16.1\"}\n")]);
        for tag in ["v0.16.1", "v0.16.2-rc.1"] {
            run_git(&repo.root, &["tag", tag]);
        }
        assert!(warnings(&repo.root).is_empty());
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
                ".github/release-please-manifest.json is at 0.0.0, older than the latest release tag v1.2.2, so release-please would propose versions that already exist. Fix: set \".\" to \"1.2.2\" in .github/release-please-manifest.json (docs/migrate.md#the-release-history)".to_owned()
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

    const PACKAGE_LINE: &str = ".github/release-please-config.json gets release-type simple, which does not bump the version in Cargo.toml [package]. Fix: after --write, set \"release-type\": \"rust\" for the \".\" package (docs/migrate.md#the-release-history)";
    const NODE_LINE: &str = ".github/release-please-config.json gets release-type simple, which does not bump the version in package.json. Fix: after --write, set \"release-type\": \"node\" for the \".\" package, and seedReleaseType = \"node\" in the scaffold config so release-automerge accepts package.json (docs/migrate.md#the-release-history)";
    const PACKAGE_JSON_EXTRA_LINE: &str = ".github/release-please-config.json gets release-type simple, which does not bump the version in package.json. Fix: after --write, add {\"type\": \"json\", \"path\": \"package.json\", \"jsonpath\": \"$.version\"} to \"extra-files\" of the \".\" package (docs/migrate.md#the-release-history)";
    const WORKSPACE_LINE: &str = ".github/release-please-config.json gets release-type simple, which does not bump the version in Cargo.toml [workspace.package]. Fix: after --write, add {\"type\": \"toml\", \"path\": \"Cargo.toml\", \"jsonpath\": \"$.workspace.package.version\"} to \"extra-files\" of the \".\" package (docs/migrate.md#the-release-history)";
    const TAG_WORKFLOW: &str = "name: Release\non:\n  push:\n    tags: [\"v*\"]\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n      - run: gh release create \"$GITHUB_REF_NAME\"\n";

    fn expected_tag_line(path: &str) -> String {
        format!(
            "{path} runs on a tag push, and release-please also creates the tag and a published GitHub release, so a step there that creates the release again fails. Fix: make it upload to the release release-please creates (docs/migrate.md#the-release-history)"
        )
    }

    fn expected_fragment_line(dir: &str) -> String {
        format!(
            "{dir}/ holds changelog fragments, and release-please also writes CHANGELOG.md from the commit messages. Fix: keep one: drop the fragment tool, or set \"skip-changelog\": true in .github/release-please-config.json after --write (docs/migrate.md#the-release-history)"
        )
    }

    fn published(root: &Path) -> Vec<String> {
        detect(root).release_warnings(ReleaseShape::Published)
    }

    #[test]
    fn a_cargo_version_that_simple_would_not_bump_is_warned_about_with_the_fix_for_its_section() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            "Cargo.toml",
            "[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.dependencies]\nserde = { version = \"1.0.0\" }\n\n[workspace.package]\nversion = \"1.0.0\"\n",
        );
        assert_eq!(published(dir.path()), vec![WORKSPACE_LINE.to_owned()]);
        put(
            dir.path(),
            "Cargo.toml",
            "[package]\nname = \"x\"\nversion = \"0.3.0\"\n\n[workspace.package]\nversion = \"1.0.0\"\n",
        );
        assert_eq!(
            published(dir.path()),
            vec![PACKAGE_LINE.to_owned()],
            "[package] wins: the root is a crate, which the rust type bumps"
        );
    }

    #[test]
    fn the_cargo_version_is_read_even_when_package_json_holds_one_first() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "package.json", "{\"version\": \"9.9.9\"}\n");
        put(
            dir.path(),
            "Cargo.toml",
            "[workspace.package]\nversion = \"1.0.0\"\n",
        );
        assert_eq!(
            published(dir.path()),
            vec![WORKSPACE_LINE.to_owned(), NODE_LINE.to_owned()],
            "the node type and an extra-files entry for Cargo.toml go together"
        );
    }

    #[test]
    fn a_package_json_version_that_simple_would_not_bump_is_warned_about_with_the_node_fix() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            "package.json",
            "{\"name\": \"x\", \"version\": \"2.0.0\"}\n",
        );
        assert_eq!(published(dir.path()), vec![NODE_LINE.to_owned()]);
    }

    #[test]
    fn beside_a_crate_the_package_json_fix_is_an_extra_file_because_the_type_is_then_rust() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "package.json", "{\"version\": \"0.3.0\"}\n");
        put(
            dir.path(),
            "Cargo.toml",
            "[package]\nname = \"x\"\nversion = \"0.3.0\"\n",
        );
        assert_eq!(
            published(dir.path()),
            vec![PACKAGE_LINE.to_owned(), PACKAGE_JSON_EXTRA_LINE.to_owned()]
        );
    }

    #[test]
    fn no_package_json_warning_without_a_version_when_a_type_is_set_the_config_is_kept_or_the_shape_is_cargo_dist()
     {
        let versioned = "{\"version\": \"2.0.0\"}\n";
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "package.json", "{\"private\": true}\n");
        assert!(published(dir.path()).is_empty(), "there is no version");
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "package.json", versioned);
        put(
            dir.path(),
            workflow_path!("release-please.yml"),
            NODE_WORKFLOW,
        );
        assert!(published(dir.path()).is_empty(), "a workflow sets the type");
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "package.json", versioned);
        put(dir.path(), CONFIG, "{\"release-type\": \"simple\"}\n");
        assert!(
            published(dir.path()).is_empty(),
            "the config is the repository's own"
        );
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "package.json", versioned);
        assert!(
            detect(dir.path())
                .release_warnings(ReleaseShape::CargoDist)
                .is_empty(),
            "the release is cargo-dist's"
        );
    }

    #[test]
    fn no_cargo_warning_when_a_type_is_set_the_config_is_kept_there_is_no_version_or_the_shape_is_cargo_dist()
     {
        let cargo = "[package]\nname = \"x\"\nversion = \"0.3.0\"\n";
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "Cargo.toml", cargo);
        put(
            dir.path(),
            workflow_path!("release-please.yml"),
            NODE_WORKFLOW,
        );
        assert!(published(dir.path()).is_empty(), "a workflow sets the type");
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "Cargo.toml", cargo);
        put(dir.path(), CONFIG, "{\"packages\": {\".\": {}}}\n");
        assert!(
            published(dir.path()).is_empty(),
            "the config is the repository's own"
        );
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            "Cargo.toml",
            "[dependencies]\nserde = { version = \"1.0.0\" }\n",
        );
        assert!(
            published(dir.path()).is_empty(),
            "a dependency's version is not the crate's"
        );
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "Cargo.toml", cargo);
        assert!(
            detect(dir.path())
                .release_warnings(ReleaseShape::CargoDist)
                .is_empty(),
            "cargo-dist seeds rust"
        );
    }

    #[test]
    fn a_workflow_that_runs_on_a_tag_push_is_named_in_the_published_shape_only() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), workflow_path!("release.yml"), TAG_WORKFLOW);
        put(
            dir.path(),
            ".github/workflows/scalar.yaml",
            "'on':\n  push:\n    tags: \"v*\"\njobs: {}\n",
        );
        put(
            dir.path(),
            workflow_path!("null.yml"),
            "on:\n  push:\n    tags:\njobs: {}\n",
        );
        assert_eq!(
            published(dir.path()),
            vec![
                expected_tag_line(workflow_path!("null.yml")),
                expected_tag_line(workflow_path!("release.yml")),
                expected_tag_line(".github/workflows/scalar.yaml"),
            ]
        );
        assert!(
            detect(dir.path())
                .release_warnings(ReleaseShape::CargoDist)
                .is_empty(),
            "under cargo-dist the tag-triggered release.yml is the scaffold's own"
        );
    }

    #[test]
    fn a_workflow_that_does_not_run_on_a_tag_push_or_runs_release_please_is_not_named() {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in [
            (
                "branches.yml",
                "on:\n  push:\n    branches: [main]\njobs: {}\n",
            ),
            ("push.yml", "on: push\njobs: {}\n"),
            ("list.yml", "on: [push]\njobs: {}\n"),
            ("broken.yml", "on: [\n"),
            ("notes.txt", TAG_WORKFLOW),
        ] {
            put(dir.path(), &format!("{WORKFLOWS_PREFIX}{name}"), text);
        }
        put(
            dir.path(),
            workflow_path!("release-please.yml"),
            "on:\n  push:\n    tags: [\"v*\"]\njobs:\n  r:\n    steps:\n      - uses: googleapis/release-please-action@v4\n",
        );
        assert!(
            published(dir.path()).is_empty(),
            "{:?}",
            published(dir.path())
        );
    }

    #[test]
    fn a_changelog_fragment_folder_is_named_in_every_shape() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "changelog.d/one.md", "a\n");
        put(dir.path(), ".changeset/two.md", "b\n");
        std::fs::create_dir_all(dir.path().join(".changes")).unwrap();
        std::fs::create_dir_all(dir.path().join("newsfragments")).unwrap();
        let all = vec![
            expected_fragment_line("changelog.d"),
            expected_fragment_line(".changeset"),
            expected_fragment_line(".changes"),
            expected_fragment_line("newsfragments"),
        ];
        assert_eq!(published(dir.path()), all);
        assert_eq!(
            detect(dir.path()).release_warnings(ReleaseShape::CargoDist),
            all
        );
    }

    #[test]
    fn a_fragment_name_that_is_a_file_or_nothing_at_all_gives_no_warning_and_simple_stays_the_seed()
    {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "changelog.d", "not a folder\n");
        assert!(published(dir.path()).is_empty());
        let empty = tempfile::tempdir().unwrap();
        let history = detect(empty.path());
        assert!(history.release_warnings(ReleaseShape::Published).is_empty());
        assert_eq!(history.seed().release_type, None);
    }

    #[test]
    fn the_files_at_the_root_are_read_until_they_move_and_the_moved_ones_win() {
        let repo = git_repo(&[(ROOT_MANIFEST, "{\".\": \"1.0.0\"}\n")]);
        assert_eq!(detect(&repo.root).manifest, Some(ROOT_MANIFEST));
        assert_eq!(manifest_version(&repo.root), Some("1.0.0".to_owned()));
        std::fs::create_dir(repo.root.join(".github")).unwrap();
        put(&repo.root, MANIFEST, "{\".\": \"2.0.0\"}\n");
        assert_eq!(detect(&repo.root).manifest, Some(MANIFEST));
        assert_eq!(manifest_version(&repo.root), Some("2.0.0".to_owned()));
    }
}
