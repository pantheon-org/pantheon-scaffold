//! Reading and writing the pins `upgrade` moves: the package version and checksum in `scaffold.pkl`, and the runner version
//! in `.mise.toml` and, where the config sets it, in `options.runnerVersion`. Ported from `runner/src/pins.ts`.
//!
//! The TypeScript matches the section form of the runner's `mise.toml` entry with a look-ahead pattern, which the `regex`
//! crate does not have, so that one form is found by reading the lines. Everything else is a plain pattern.

use crate::semver::NotAVersion;
use std::path::Path;

use crate::release_automerge::assigned_values;

/// The mise tool key the runner binary is installed under.
pub const RUNNER_TOOL: &str = "github:pantheon-org/pantheon-scaffold";

/// The file the package owns and the runner pin lives in. `mise.toml` is the repository's own, seeded once.
pub const MISE_CONFIG: &str = ".mise.toml";

/// Why the pins of a repository could not be read or moved.
#[derive(Debug)]
#[non_exhaustive]
pub enum PinError {
    /// `.mise.toml` has no runner entry with a version.
    NoRunnerEntry,
    /// `.mise.toml` has more than one runner entry.
    SeveralRunnerEntries,
    /// A file the pins are in is not there.
    NotFound {
        file: String,
        root: std::path::PathBuf,
    },
    /// A file the pins are in could not be read.
    Read {
        file: String,
        source: std::io::Error,
    },
    /// The config has no package amends line.
    NoAmends { file: String },
    /// The config has more than one package amends line.
    SeveralAmends { file: String },
    /// The runner is pinned in `mise.toml`, the layout of 0.4 and earlier.
    OldLayout,
    /// The config sets the runner version to an expression.
    RunnerVersionExpression { file: String, line: usize },
    /// The next version is not a version.
    Version(NotAVersion),
    /// The next checksum is not 64 lowercase hex characters.
    BadChecksum,
    /// A file could not be written.
    Write {
        file: String,
        source: std::io::Error,
    },
}

impl std::fmt::Display for PinError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        const AMENDS: &str = "amends line for the pantheon-scaffold package";
        match self {
            Self::NoRunnerEntry => {
                write!(f, "{MISE_CONFIG}: no {RUNNER_TOOL} entry with a version")
            }
            Self::SeveralRunnerEntries => write!(
                f,
                "{MISE_CONFIG}: more than one {RUNNER_TOOL} entry, the runner will not guess which to change"
            ),
            Self::NotFound { file, root } => {
                write!(f, "{file} not found in {}", root.display())
            }
            Self::Read { file, source } | Self::Write { file, source } => {
                write!(f, "{file}: {source}")
            }
            Self::NoAmends { file } => write!(f, "{file}: no {AMENDS}"),
            Self::SeveralAmends { file } => write!(
                f,
                "{file}: more than one {AMENDS}, the runner will not guess which to change"
            ),
            Self::OldLayout => write!(
                f,
                "the runner pin is in mise.toml, the layout of 0.4 and earlier, so upgrade with the runner pinned there: \
                 `mise x -- pantheon-scaffold upgrade <version>`, following {OLD_LAYOUT_NOTES}"
            ),
            Self::RunnerVersionExpression { file, line } => write!(
                f,
                "{file}:{line}: {RUNNER_OPTION} is an expression, which upgrade cannot move, and the render would pin the runner it gives: \
                 remove the line, so the runner has the version of the package, or write the version as plain text"
            ),
            Self::Version(cause) => cause.fmt(f),
            Self::BadChecksum => f.write_str("the checksum is not 64 hex characters"),
        }
    }
}

impl std::error::Error for PinError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read { source, .. } | Self::Write { source, .. } => Some(source),
            Self::Version(cause) => Some(cause),
            Self::NoRunnerEntry
            | Self::SeveralRunnerEntries
            | Self::NotFound { .. }
            | Self::NoAmends { .. }
            | Self::SeveralAmends { .. }
            | Self::OldLayout
            | Self::RunnerVersionExpression { .. }
            | Self::BadChecksum => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Pins {
    pub package_version: String,
    pub checksum: Option<String>,
    pub runner_version: String,
}

#[derive(Debug)]
pub struct NewPins<'a> {
    pub version: &'a str,
    pub checksum: &'a str,
}

// All pin locations live in this file, so a consumer that keeps the pin somewhere else changes one place.
fn amends_pattern() -> &'static regex::Regex {
    static RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r#"(amends "package://github\.com/pantheon-org/pantheon-scaffold/releases/download/v)([^/"]+)(/pantheon-scaffold@)([^:#"]+)(?:::sha256:([0-9a-f]{64}))?(#/Config\.pkl")"#,
        )
        .expect("valid")
    });
    &RE
}

/// The address of the package a config amends, checksum included, or `None` for a config that amends something else.
#[must_use]
pub fn amended_package(config: &str) -> Option<String> {
    let found = amends_pattern().find(config)?.as_str();
    found
        .strip_prefix("amends \"")?
        .strip_suffix('"')
        .map(str::to_owned)
}

// Every import of the same package (Builtins.pkl, Tools.pkl, ...) has to move with the amends line, or the render mixes two
// versions of the package.
fn import_pattern() -> &'static regex::Regex {
    static RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r#"(import\*? "package://github\.com/pantheon-org/pantheon-scaffold/releases/download/v)([^/"]+)(/pantheon-scaffold@)([^:#"]+)(?:::sha256:[0-9a-f]{64})?(#/[^"]+")"#,
        )
        .expect("valid")
    });
    &RE
}

/// Where the runner's version sits in `.mise.toml` or in the config: the span of the version text.
struct ToolHit {
    version: std::ops::Range<usize>,
}

fn tool_string_pattern() -> &'static regex::Regex {
    static RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(&format!(
            r#"(?m)^(\s*"{}"\s*=\s*")([^"]+)(")"#,
            regex::escape(RUNNER_TOOL)
        ))
        .expect("valid")
    });
    &RE
}

fn tool_table_pattern() -> &'static regex::Regex {
    static RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(&format!(
            r#"(?m)^(\s*"{}"\s*=\s*\{{[^}}\n]*?\bversion\s*=\s*")([^"]+)(")"#,
            regex::escape(RUNNER_TOOL)
        ))
        .expect("valid")
    });
    &RE
}

/// The section form mise writes when a tool has options: `[tools."..."]` followed by lines that do not open another
/// section, one of them the version. The first version line that has a value is the one. Found by reading the lines,
/// because the TypeScript pattern for it uses a look-ahead.
fn section_hits(mise: &str) -> Vec<ToolHit> {
    let header = regex::Regex::new(&format!(
        r#"^\[tools\."{}"\][ \t]*$"#,
        regex::escape(RUNNER_TOOL)
    ))
    .expect("valid");
    let version_line = regex::Regex::new(r#"^[ \t]*version[ \t]*=[ \t]*""#).expect("valid");
    let mut lines = Vec::new();
    let mut offset = 0;
    for line in mise.split('\n') {
        lines.push((offset, line));
        offset += line.len() + 1;
    }
    let mut hits = Vec::new();
    for (i, (_, line)) in lines.iter().enumerate() {
        // A header with nothing after it has no version line to find, so it is not an entry.
        if !header.is_match(line) {
            continue;
        }
        for (line_start, text) in &lines[i + 1..] {
            if text.starts_with('[') {
                break;
            }
            let Some(opening) = version_line.find(text) else {
                continue;
            };
            let value_start = line_start + opening.end();
            let Some(length) = mise[value_start..].find('"').filter(|n| *n > 0) else {
                continue;
            };
            hits.push(ToolHit {
                version: value_start..value_start + length,
            });
            break;
        }
    }
    hits
}

fn tool_hits(mise: &str) -> Vec<ToolHit> {
    let from_pattern = |re: &regex::Regex| -> Vec<ToolHit> {
        re.captures_iter(mise)
            .map(|c| ToolHit {
                version: c.get(2).expect("the version group").range(),
            })
            .collect()
    };
    let mut hits = from_pattern(tool_string_pattern());
    hits.extend(from_pattern(tool_table_pattern()));
    hits.extend(section_hits(mise));
    hits
}

fn tool_match(mise: &str) -> Result<ToolHit, PinError> {
    let mut hits = tool_hits(mise);
    match hits.len() {
        0 => Err(PinError::NoRunnerEntry),
        1 => Ok(hits.remove(0)),
        _ => Err(PinError::SeveralRunnerEntries),
    }
}

fn read_text(root: &Path, file: &str) -> Result<String, PinError> {
    let path = root.join(file);
    if !path.exists() {
        return Err(PinError::NotFound {
            file: file.to_owned(),
            root: root.to_owned(),
        });
    }
    std::fs::read_to_string(&path).map_err(|source| PinError::Read {
        file: file.to_owned(),
        source,
    })
}

/// The one amends line of the package. None, or more than one, is an error, so the runner never guesses which to change.
fn only_amends<'t>(text: &'t str, file: &str) -> Result<regex::Captures<'t>, PinError> {
    let mut hits = amends_pattern().captures_iter(text);
    match (hits.next(), hits.next()) {
        (None, _) => Err(PinError::NoAmends {
            file: file.to_owned(),
        }),
        (Some(_), Some(_)) => Err(PinError::SeveralAmends {
            file: file.to_owned(),
        }),
        (Some(hit), None) => Ok(hit),
    }
}

/// The package version a config's text amends, `None` when it has no single amends line of the package.
#[must_use]
pub fn package_version_in(text: &str) -> Option<String> {
    only_amends(text, "config")
        .ok()
        .map(|amends| amends[4].to_owned())
}

/// Reads the package version and checksum from the config's amends line, and the runner version from `.mise.toml`.
///
/// # Errors
/// Returns an error when the config or `.mise.toml` is missing or unreadable, the config has no or more than one package amends line, or `.mise.toml` has no or more than one runner entry.
pub fn read_pins(root: &Path, config: &str) -> Result<Pins, PinError> {
    let pkl = read_text(root, config)?;
    let amends = only_amends(&pkl, config)?;
    let mise = read_text(root, MISE_CONFIG).map_err(|e| old_layout(root).unwrap_or(e))?;
    let tool = tool_match(&mise)?;
    Ok(Pins {
        package_version: amends[4].to_owned(),
        checksum: amends.get(5).map(|m| m.as_str().to_owned()),
        runner_version: mise[tool.version.clone()].to_owned(),
    })
}

/// What to say instead of "`.mise.toml` not found" where `mise.toml` holds the runner pin: the layout of 0.4 and earlier, which
/// only the runner pinned there can upgrade.
fn old_layout(root: &Path) -> Option<PinError> {
    let mise = read_text(root, "mise.toml").ok()?;
    (!root.join(MISE_CONFIG).exists() && mise.contains(RUNNER_TOOL)).then_some(PinError::OldLayout)
}

const OLD_LAYOUT_NOTES: &str = "https://github.com/pantheon-org/pantheon-scaffold/blob/main/docs/adopting.md#upgrading-from-04x";

/// How many imports of the package the config has, which move with the amends line.
///
/// # Errors
/// Returns an error when the config file is missing or cannot be read.
pub fn count_package_imports(root: &Path, config: &str) -> Result<usize, PinError> {
    Ok(import_pattern()
        .find_iter(&read_text(root, config)?)
        .count())
}

/// The option that names the runner version in a config. The package reads it before its own version, so an old one left there puts the
/// old runner back in `.mise.toml` at the next render (#1093).
const RUNNER_OPTION: &str = "runnerVersion";

/// A value of the option that is all on its own: a plain string, or `null`, which leaves the option unset.
fn plain_value_pattern() -> &'static regex::Regex {
    static RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r#"^\s*(?:"([^"\\\r\n]+)"|null)[ \t]*(?:[;}\r\n]|//|/\*|$)"#)
            .expect("valid")
    });
    &RE
}

/// Where the config's text sets the runner version. An expression is an error, because the runner cannot rewrite it and the render
/// would go by it.
fn runner_option_hits(text: &str, file: &str) -> Result<Vec<ToolHit>, PinError> {
    let mut hits = Vec::new();
    for start in assigned_values(text, RUNNER_OPTION) {
        let Some(value) = plain_value_pattern().captures(&text[start..]) else {
            let line = text[..start].matches('\n').count() + 1;
            return Err(PinError::RunnerVersionExpression {
                file: file.to_owned(),
                line,
            });
        };
        if let Some(version) = value.get(1) {
            hits.push(ToolHit {
                version: start + version.start()..start + version.end(),
            });
        }
    }
    Ok(hits)
}

/// The runner versions the config's text sets with `options.runnerVersion`, which move with the other pins. Empty when it leaves the
/// option unset.
///
/// # Errors
/// Returns an error that names the line when the option is set to an expression rather than a plain version.
pub fn runner_options(text: &str, file: &str) -> Result<Vec<String>, PinError> {
    Ok(runner_option_hits(text, file)?
        .into_iter()
        .map(|hit| text[hit.version].to_owned())
        .collect())
}

/// The config text with every runner version it sets moved to `version`.
fn moved_runner_options(text: &str, file: &str, version: &str) -> Result<String, PinError> {
    let mut moved = text.to_owned();
    // From the last to the first, so the spans before it still hold.
    for hit in runner_option_hits(text, file)?.into_iter().rev() {
        moved.replace_range(hit.version, version);
    }
    Ok(moved)
}

fn check_next(next: &NewPins) -> Result<(), PinError> {
    if crate::semver::parse_semver(next.version).is_none() {
        return Err(PinError::Version(NotAVersion {
            text: next.version.to_owned(),
        }));
    }
    if next.checksum.len() != 64
        || !next
            .checksum
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(PinError::BadChecksum);
    }
    Ok(())
}

/// The text with every import of the package moved to the new version and checksum.
fn moved_imports_text(text: &str, next: &NewPins) -> String {
    let (version, checksum) = (next.version, next.checksum);
    import_pattern()
        .replace_all(text, |c: &regex::Captures| {
            format!(
                "{}{version}{}{version}::sha256:{checksum}{}",
                &c[1], &c[3], &c[5]
            )
        })
        .into_owned()
}

/// The config text with the amends line and every import of the package moved to the new version and checksum.
fn moved_config(pkl: &str, next: &NewPins) -> String {
    let (version, checksum) = (next.version, next.checksum);
    let new_pkl = amends_pattern().replace_all(pkl, |c: &regex::Captures| {
        format!(
            "{}{version}{}{version}::sha256:{checksum}{}",
            &c[1], &c[3], &c[6]
        )
    });
    moved_imports_text(&new_pkl, next)
}

/// A Preset's text with every import of the package moved to the new version and checksum, and how many imports there are, or
/// `None` when there is nothing to change: no import of the package, or all of them already there. A Preset that imports the package
/// at another version than the config makes pkl stop with `Module version conflict`, so `upgrade` moves them together.
///
/// # Errors
/// Returns an error when the next version is not a version or its checksum is not 64 lowercase hex characters.
pub fn moved_imports(text: &str, next: &NewPins) -> Result<Option<(String, usize)>, PinError> {
    check_next(next)?;
    let count = import_pattern().find_iter(text).count();
    let moved = moved_imports_text(text, next);
    Ok((moved != text).then_some((moved, count)))
}

/// Rewrites both files in memory first, and writes either only when both rewrites worked.
///
/// # Errors
/// Returns an error when the next version or checksum is invalid, either file is missing or unreadable, the config has no or more than one package amends line, `.mise.toml` has no or more than one runner entry, the config sets `runnerVersion` to an expression, or a file cannot be written.
pub fn write_pins(root: &Path, config: &str, next: &NewPins) -> Result<(), PinError> {
    check_next(next)?;
    let pkl = read_text(root, config)?;
    let mise = read_text(root, MISE_CONFIG)?;
    only_amends(&pkl, config)?;
    let tool = tool_match(&mise)?;
    let version = next.version;
    let new_pkl = moved_config(&moved_runner_options(&pkl, config, version)?, next);
    let new_mise = format!(
        "{}{version}{}",
        &mise[..tool.version.start],
        &mise[tool.version.end..]
    );
    crate::atomic::write(&root.join(config), new_pkl).map_err(|source| PinError::Write {
        file: config.to_owned(),
        source,
    })?;
    crate::atomic::write(&root.join(MISE_CONFIG), new_mise).map_err(|source| PinError::Write {
        file: MISE_CONFIG.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{get, put};

    fn h(c: char) -> String {
        c.to_string().repeat(64)
    }

    fn amends(v: &str, sum: Option<&str>) -> String {
        let checksum = sum.map(|s| format!("::sha256:{s}")).unwrap_or_default();
        format!(
            "amends \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v{v}/pantheon-scaffold@{v}{checksum}#/Config.pkl\""
        )
    }

    fn pkl(v: &str, sum: Option<&str>) -> String {
        format!(
            "{}\n\noptions {{ ecosystem = \"rust\"; toolchain = \"1.96.1\" }}\n",
            amends(v, sum)
        )
    }

    #[test]
    fn the_amended_package_is_the_whole_address_with_its_checksum() {
        let sum = h('a');
        assert_eq!(
            amended_package(&pkl("0.13.5", Some(&sum))),
            Some(format!(
                "package://github.com/pantheon-org/pantheon-scaffold/releases/download/v0.13.5/pantheon-scaffold@0.13.5::sha256:{sum}#/Config.pkl"
            ))
        );
        assert_eq!(amended_package("amends \"pkl/Config.pkl\"\n"), None);
    }

    fn mise(v: &str) -> String {
        format!("[tools]\nbun = \"1.4.2\"\n\"{RUNNER_TOOL}\" = \"{v}\"\npkl = \"0.32.2\"\n")
    }

    fn repo(v: &str, sum: Option<&str>) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "scaffold.pkl", &pkl(v, sum));
        put(dir.path(), MISE_CONFIG, &mise(v));
        dir
    }

    fn pins(root: &Path) -> Pins {
        read_pins(root, "scaffold.pkl").unwrap()
    }

    fn write(root: &Path, version: &str, checksum: &str) -> Result<(), PinError> {
        write_pins(root, "scaffold.pkl", &NewPins { version, checksum })
    }

    fn error(result: Result<Pins, PinError>) -> String {
        result.unwrap_err().to_string()
    }

    #[test]
    fn reads_the_package_version_its_checksum_and_the_runner_pin() {
        let dir = repo("0.1.0", Some(&h('a')));
        assert_eq!(
            pins(dir.path()),
            Pins {
                package_version: "0.1.0".into(),
                checksum: Some(h('a')),
                runner_version: "0.1.0".into()
            }
        );
    }

    #[test]
    fn a_file_with_no_checksum_yet_reads_as_none() {
        assert_eq!(pins(repo("0.1.0", None).path()).checksum, None);
    }

    #[test]
    fn writes_the_new_version_into_the_tag_the_file_name_and_the_runner_pin_and_the_new_checksum_touching_nothing_else()
     {
        let dir = repo("0.1.0", Some(&h('a')));
        write(dir.path(), "0.2.0", &h('c')).unwrap();
        assert_eq!(get(dir.path(), "scaffold.pkl"), pkl("0.2.0", Some(&h('c'))));
        assert_eq!(get(dir.path(), MISE_CONFIG), mise("0.2.0"));
    }

    #[test]
    fn a_checksum_is_added_when_there_was_none() {
        let dir = repo("0.1.0", None);
        write(dir.path(), "0.2.0", &h('c')).unwrap();
        assert!(get(dir.path(), "scaffold.pkl").contains(&format!(
            "pantheon-scaffold@0.2.0::sha256:{}#/Config.pkl",
            h('c')
        )));
    }

    #[test]
    fn a_pre_release_version_is_written_as_given() {
        let dir = repo("0.1.0", Some(&h('a')));
        write(dir.path(), "0.2.0-rc.1", &h('c')).unwrap();
        assert_eq!(pins(dir.path()).package_version, "0.2.0-rc.1");
    }

    #[test]
    fn the_table_form_of_the_runner_pin_is_rewritten_too() {
        let dir = repo("0.1.0", Some(&h('a')));
        put(
            dir.path(),
            MISE_CONFIG,
            &format!(
                "[tools]\n\"{RUNNER_TOOL}\" = {{ version = \"0.1.0\", version_prefix = \"v\" }}\n"
            ),
        );
        write(dir.path(), "0.2.0", &h('c')).unwrap();
        assert_eq!(
            get(dir.path(), MISE_CONFIG),
            format!(
                "[tools]\n\"{RUNNER_TOOL}\" = {{ version = \"0.2.0\", version_prefix = \"v\" }}\n"
            )
        );
    }

    #[test]
    fn a_scaffold_pkl_with_no_amends_line_for_the_package_or_two_is_an_error_that_names_the_file() {
        let none = repo("0.1.0", None);
        put(
            none.path(),
            "scaffold.pkl",
            "amends \"../local/Config.pkl\"\n",
        );
        assert_eq!(
            error(read_pins(none.path(), "scaffold.pkl")),
            "scaffold.pkl: no amends line for the pantheon-scaffold package"
        );
        let two = repo("0.1.0", None);
        put(
            two.path(),
            "scaffold.pkl",
            &format!("{}\n{}\n", amends("0.1.0", None), amends("0.1.0", None)),
        );
        assert_eq!(
            error(read_pins(two.path(), "scaffold.pkl")),
            "scaffold.pkl: more than one amends line for the pantheon-scaffold package, the runner will not guess which to change"
        );
    }

    #[test]
    fn a_mise_toml_without_the_runner_tool_or_with_two_is_an_error() {
        let none = repo("0.1.0", None);
        put(none.path(), MISE_CONFIG, "[tools]\nbun = \"1.4.2\"\n");
        assert_eq!(
            error(read_pins(none.path(), "scaffold.pkl")),
            format!("{MISE_CONFIG}: no {RUNNER_TOOL} entry with a version")
        );
        let two = repo("0.1.0", None);
        put(
            two.path(),
            MISE_CONFIG,
            &format!("{}\"{RUNNER_TOOL}\" = \"0.1.0\"\n", mise("0.1.0")),
        );
        assert_eq!(
            error(read_pins(two.path(), "scaffold.pkl")),
            format!(
                "{MISE_CONFIG}: more than one {RUNNER_TOOL} entry, the runner will not guess which to change"
            )
        );
    }

    #[test]
    fn a_missing_file_is_an_error_not_a_crash() {
        let dir = tempfile::tempdir().unwrap();
        let message = error(read_pins(dir.path(), "scaffold.pkl"));
        assert_eq!(
            message,
            format!("scaffold.pkl not found in {}", dir.path().display())
        );
        let only_pkl = tempfile::tempdir().unwrap();
        put(only_pkl.path(), "scaffold.pkl", &pkl("0.1.0", None));
        assert_eq!(
            error(read_pins(only_pkl.path(), "scaffold.pkl")),
            format!("{MISE_CONFIG} not found in {}", only_pkl.path().display())
        );
    }

    #[test]
    fn a_runner_pin_in_mise_toml_says_how_to_upgrade_from_that_layout() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "scaffold.pkl", &pkl("0.4.2", None));
        put(
            dir.path(),
            "mise.toml",
            &format!("[tools]\n\"{RUNNER_TOOL}\" = \"0.4.2\"\n"),
        );
        let message = error(read_pins(dir.path(), "scaffold.pkl"));
        assert!(
            message.starts_with("the runner pin is in mise.toml"),
            "{message}"
        );
        assert!(message.contains("mise x -- pantheon-scaffold upgrade <version>"));
        assert!(message.ends_with("docs/adopting.md#upgrading-from-04x"));
        // A mise.toml without the pin is not that layout.
        put(dir.path(), "mise.toml", "[tools]\nbun = \"1.4.2\"\n");
        assert_eq!(
            error(read_pins(dir.path(), "scaffold.pkl")),
            format!("{MISE_CONFIG} not found in {}", dir.path().display())
        );
    }

    #[test]
    fn nothing_is_written_when_one_of_the_two_files_cannot_be_rewritten() {
        let dir = repo("0.1.0", Some(&h('a')));
        put(dir.path(), MISE_CONFIG, "[tools]\nbun = \"1.4.2\"\n");
        let before = get(dir.path(), "scaffold.pkl");
        assert!(write(dir.path(), "0.2.0", &h('c')).is_err());
        assert_eq!(get(dir.path(), "scaffold.pkl"), before);
    }

    #[test]
    fn a_version_or_checksum_that_is_not_valid_is_refused_before_anything_is_written() {
        let dir = repo("0.1.0", Some(&h('a')));
        let before = (
            get(dir.path(), "scaffold.pkl"),
            get(dir.path(), MISE_CONFIG),
        );
        let error = write(dir.path(), "latest", &h('c')).unwrap_err();
        assert!(matches!(error, PinError::Version(_)), "{error:?}");
        assert_eq!(error.to_string(), "\"latest\" is not a version");
        let error = write(dir.path(), "0.2.0", "abc").unwrap_err();
        assert!(matches!(error, PinError::BadChecksum), "{error:?}");
        assert_eq!(error.to_string(), "the checksum is not 64 hex characters");
        assert!(
            write(dir.path(), "0.2.0", &"A".repeat(64)).is_err(),
            "upper case hex is not accepted"
        );
        assert!(
            write(dir.path(), "0.2.0", &format!("{}\n", h('a'))).is_err(),
            "a trailing newline is not accepted"
        );
        assert_eq!(
            (
                get(dir.path(), "scaffold.pkl"),
                get(dir.path(), MISE_CONFIG)
            ),
            before
        );
    }

    // The form mise itself writes when a tool has options: a section with a version line.
    fn section(v: &str, extra: &str) -> String {
        format!(
            "[settings]\nlockfile = true\n\n[tools]\npkl = \"0.32.2\"\n\n[tools.\"{RUNNER_TOOL}\"]\n{extra}version = \"{v}\"\n\n[env]\nX = \"1\"\nversion = \"9.9.9\"\n"
        )
    }

    #[test]
    fn the_section_form_of_the_runner_pin_is_read_and_rewritten_and_nothing_else_with_a_version_line_is_touched()
     {
        let dir = repo("0.1.0", Some(&h('a')));
        put(dir.path(), MISE_CONFIG, &section("0.1.0", ""));
        assert_eq!(pins(dir.path()).runner_version, "0.1.0");
        write(dir.path(), "0.2.0", &h('c')).unwrap();
        assert_eq!(get(dir.path(), MISE_CONFIG), section("0.2.0", ""));
    }

    #[test]
    fn a_section_with_other_options_before_the_version_is_handled() {
        let dir = repo("0.1.0", Some(&h('a')));
        put(
            dir.path(),
            MISE_CONFIG,
            &section("0.1.0", "version_prefix = \"v\"\n"),
        );
        write(dir.path(), "0.2.0", &h('c')).unwrap();
        assert_eq!(
            get(dir.path(), MISE_CONFIG),
            section("0.2.0", "version_prefix = \"v\"\n")
        );
    }

    #[test]
    fn the_pin_in_a_section_that_is_the_last_thing_in_the_file_is_handled() {
        let dir = repo("0.1.0", Some(&h('a')));
        put(
            dir.path(),
            MISE_CONFIG,
            &format!("[tools.\"{RUNNER_TOOL}\"]\nversion = \"0.1.0\""),
        );
        write(dir.path(), "0.2.0", &h('c')).unwrap();
        assert_eq!(
            get(dir.path(), MISE_CONFIG),
            format!("[tools.\"{RUNNER_TOOL}\"]\nversion = \"0.2.0\"")
        );
    }

    #[test]
    fn a_section_header_with_trailing_blanks_and_a_version_line_with_extra_spacing_are_handled() {
        let dir = repo("0.1.0", Some(&h('a')));
        put(
            dir.path(),
            MISE_CONFIG,
            &format!("[tools.\"{RUNNER_TOOL}\"] \t\n \tversion\t=   \"0.1.0\"\n"),
        );
        assert_eq!(pins(dir.path()).runner_version, "0.1.0");
        write(dir.path(), "0.2.0", &h('c')).unwrap();
        assert_eq!(
            get(dir.path(), MISE_CONFIG),
            format!("[tools.\"{RUNNER_TOOL}\"] \t\n \tversion\t=   \"0.2.0\"\n")
        );
    }

    #[test]
    fn a_version_that_appears_earlier_in_the_section_is_not_the_one_rewritten() {
        let dir = repo("0.1.0", Some(&h('a')));
        put(
            dir.path(),
            MISE_CONFIG,
            &format!("[tools.\"{RUNNER_TOOL}\"]\n# used to be 0.1.0\nversion = \"0.1.0\"\n"),
        );
        write(dir.path(), "0.2.0", &h('c')).unwrap();
        assert_eq!(
            get(dir.path(), MISE_CONFIG),
            format!("[tools.\"{RUNNER_TOOL}\"]\n# used to be 0.1.0\nversion = \"0.2.0\"\n")
        );
    }

    #[test]
    fn an_empty_version_line_in_a_section_is_skipped_for_the_next_one_with_a_value() {
        let dir = repo("0.1.0", Some(&h('a')));
        put(
            dir.path(),
            MISE_CONFIG,
            &format!("[tools.\"{RUNNER_TOOL}\"]\nversion = \"\"\nversion = \"0.1.0\"\n"),
        );
        assert_eq!(pins(dir.path()).runner_version, "0.1.0");
        write(dir.path(), "0.2.0", &h('c')).unwrap();
        assert_eq!(
            get(dir.path(), MISE_CONFIG),
            format!("[tools.\"{RUNNER_TOOL}\"]\nversion = \"\"\nversion = \"0.2.0\"\n")
        );
        put(
            dir.path(),
            MISE_CONFIG,
            &format!("[tools.\"{RUNNER_TOOL}\"]\nversion = \"\"\n"),
        );
        assert!(
            error(read_pins(dir.path(), "scaffold.pkl")).contains(&format!("no {RUNNER_TOOL}"))
        );
    }

    #[test]
    fn a_section_with_no_version_line_is_an_error_and_so_is_a_section_plus_a_one_line_entry() {
        let none = repo("0.1.0", None);
        put(
            none.path(),
            MISE_CONFIG,
            &format!(
                "[tools.\"{RUNNER_TOOL}\"]\nversion_prefix = \"v\"\n\n[env]\nversion = \"9.9.9\"\n"
            ),
        );
        assert!(
            error(read_pins(none.path(), "scaffold.pkl")).contains(&format!("no {RUNNER_TOOL}"))
        );
        let two = repo("0.1.0", None);
        put(
            two.path(),
            MISE_CONFIG,
            &format!(
                "{}\n[tools]\n\"{RUNNER_TOOL}\" = \"0.1.0\"\n",
                section("0.1.0", "")
            ),
        );
        assert!(error(read_pins(two.path(), "scaffold.pkl")).contains("more than one"));
    }

    #[test]
    fn two_sections_for_the_runner_are_an_error() {
        let dir = repo("0.1.0", None);
        let one = format!("[tools.\"{RUNNER_TOOL}\"]\nversion = \"0.1.0\"\n");
        put(dir.path(), MISE_CONFIG, &format!("{one}\n{one}"));
        assert!(error(read_pins(dir.path(), "scaffold.pkl")).contains("more than one"));
    }

    #[test]
    fn a_section_for_a_different_tool_is_not_mistaken_for_the_runner() {
        let dir = repo("0.1.0", None);
        put(
            dir.path(),
            MISE_CONFIG,
            "[tools.\"github:other/tool\"]\nversion = \"1.0.0\"\n",
        );
        assert!(
            error(read_pins(dir.path(), "scaffold.pkl")).contains(&format!("no {RUNNER_TOOL}"))
        );
    }

    // A consumer that uses builtins also imports them from the package URI, and upgrade must move every one of them with the
    // amends line, or the render mixes the new Config with the old Builtins and fails.
    fn imp(file: &str, v: &str, sum: Option<&str>, keyword: &str) -> String {
        let checksum = sum.map(|s| format!("::sha256:{s}")).unwrap_or_default();
        format!(
            "{keyword} \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v{v}/pantheon-scaffold@{v}{checksum}#/{file}\""
        )
    }

    fn with_imports(v: &str, sum: Option<&str>, imports: &[String]) -> String {
        format!(
            "{}\n{}\n\noptions {{ ecosystem = \"rust\"; toolchain = \"1.96.1\" }}\n",
            amends(v, sum),
            imports.join("\n")
        )
    }

    #[test]
    fn every_import_of_the_package_moves_to_the_new_version_and_checksum_with_the_amends_line_and_nothing_else_changes()
     {
        let dir = repo("0.1.0", Some(&h('a')));
        let before = [
            imp("Builtins.pkl", "0.1.0", Some(&h('a')), "import"),
            imp("Tools.pkl", "0.1.0", Some(&h('a')), "import"),
        ];
        put(
            dir.path(),
            "scaffold.pkl",
            &with_imports("0.1.0", Some(&h('a')), &before),
        );
        assert_eq!(
            count_package_imports(dir.path(), "scaffold.pkl").unwrap(),
            2
        );
        write(dir.path(), "0.2.0", &h('c')).unwrap();
        let after = [
            imp("Builtins.pkl", "0.2.0", Some(&h('c')), "import"),
            imp("Tools.pkl", "0.2.0", Some(&h('c')), "import"),
        ];
        assert_eq!(
            get(dir.path(), "scaffold.pkl"),
            with_imports("0.2.0", Some(&h('c')), &after)
        );
    }

    #[test]
    fn an_import_star_and_an_import_with_no_checksum_yet_are_moved_too_and_get_the_checksum() {
        let dir = repo("0.1.0", Some(&h('a')));
        let before = [
            imp("Builtins.pkl", "0.1.0", None, "import"),
            imp("Pins.pkl", "0.1.0", Some(&h('a')), "import*"),
        ];
        put(
            dir.path(),
            "scaffold.pkl",
            &with_imports("0.1.0", Some(&h('a')), &before),
        );
        write(dir.path(), "0.2.0", &h('c')).unwrap();
        let after = [
            imp("Builtins.pkl", "0.2.0", Some(&h('c')), "import"),
            imp("Pins.pkl", "0.2.0", Some(&h('c')), "import*"),
        ];
        assert_eq!(
            get(dir.path(), "scaffold.pkl"),
            with_imports("0.2.0", Some(&h('c')), &after)
        );
    }

    #[test]
    fn an_import_that_was_left_on_an_older_version_is_brought_to_the_new_one() {
        let dir = repo("0.1.0", Some(&h('a')));
        put(
            dir.path(),
            "scaffold.pkl",
            &with_imports(
                "0.2.0",
                Some(&h('c')),
                &[imp("Builtins.pkl", "0.1.0", Some(&h('a')), "import")],
            ),
        );
        write(dir.path(), "0.3.0", &h('d')).unwrap();
        assert_eq!(
            get(dir.path(), "scaffold.pkl"),
            with_imports(
                "0.3.0",
                Some(&h('d')),
                &[imp("Builtins.pkl", "0.3.0", Some(&h('d')), "import")]
            )
        );
    }

    #[test]
    fn an_import_of_something_else_a_local_file_or_another_package_is_left_alone() {
        let dir = repo("0.1.0", Some(&h('a')));
        let others = [
            "import \"pkl:reflect\"".to_owned(),
            "import \"../local/Builtins.pkl\"".to_owned(),
            "import \"package://github.com/pantheon-org/pantheon-adr/releases/download/v1.0.0/pantheon-adr@1.0.0#/X.pkl\"".to_owned(),
        ];
        let mut before = others.to_vec();
        before.push(imp("Builtins.pkl", "0.1.0", Some(&h('a')), "import"));
        put(
            dir.path(),
            "scaffold.pkl",
            &with_imports("0.1.0", Some(&h('a')), &before),
        );
        assert_eq!(
            count_package_imports(dir.path(), "scaffold.pkl").unwrap(),
            1
        );
        write(dir.path(), "0.2.0", &h('c')).unwrap();
        let mut after = others.to_vec();
        after.push(imp("Builtins.pkl", "0.2.0", Some(&h('c')), "import"));
        assert_eq!(
            get(dir.path(), "scaffold.pkl"),
            with_imports("0.2.0", Some(&h('c')), &after)
        );
    }

    #[test]
    fn a_config_with_no_imports_counts_none() {
        assert_eq!(
            count_package_imports(repo("0.1.0", None).path(), "scaffold.pkl").unwrap(),
            0
        );
        assert!(
            count_package_imports(tempfile::tempdir().unwrap().path(), "scaffold.pkl").is_err()
        );
    }
    fn import(v: &str, module: &str, sum: Option<&str>) -> String {
        let checksum = sum.map(|s| format!("::sha256:{s}")).unwrap_or_default();
        format!(
            "import \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v{v}/pantheon-scaffold@{v}{checksum}#/{module}\"\n"
        )
    }

    fn next(version: &'static str, sum: &str) -> NewPins<'static> {
        NewPins {
            version,
            checksum: Box::leak(sum.to_owned().into_boxed_str()),
        }
    }

    #[test]
    fn the_imports_of_the_package_in_a_preset_move_to_the_new_version_and_checksum() {
        let text = format!(
            "{}{}function f() = 1\n",
            import("0.1.0", "Config.pkl", Some(&h('a'))),
            import("0.1.0", "Presets.pkl", None)
        );
        let (moved, count) = moved_imports(&text, &next("0.2.0", &h('c')))
            .unwrap()
            .unwrap();
        assert_eq!(count, 2);
        assert_eq!(
            moved,
            format!(
                "{}{}function f() = 1\n",
                import("0.2.0", "Config.pkl", Some(&h('c'))),
                import("0.2.0", "Presets.pkl", Some(&h('c')))
            )
        );
    }

    #[test]
    fn a_star_import_of_the_package_moves_too() {
        let text = "import* \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v0.1.0/pantheon-scaffold@0.1.0#/*.pkl\"\n";
        let (moved, count) = moved_imports(text, &next("0.2.0", &h('c')))
            .unwrap()
            .unwrap();
        assert_eq!(count, 1);
        assert!(moved.contains(&format!(
            "v0.2.0/pantheon-scaffold@0.2.0::sha256:{}#/*.pkl",
            h('c')
        )));
    }

    #[test]
    fn a_preset_with_no_import_of_the_package_or_already_at_the_version_is_left_alone() {
        let n = next("0.2.0", &h('c'));
        assert_eq!(
            moved_imports("import \"pkl:json\"\nimport \"other.pkl\"\n", &n).unwrap(),
            None
        );
        assert_eq!(moved_imports("", &n).unwrap(), None);
        let already = import("0.2.0", "Config.pkl", Some(&h('c')));
        assert_eq!(moved_imports(&already, &n).unwrap(), None);
    }

    #[test]
    fn an_import_of_another_package_or_a_local_file_is_not_moved() {
        let text =
            "import \"package://example.com/other@1.0.0#/X.pkl\"\nimport \"../pkl/Config.pkl\"\n";
        assert_eq!(moved_imports(text, &next("0.2.0", &h('c'))).unwrap(), None);
    }

    fn with_options(v: &str, sum: &str, options: &str) -> String {
        format!("{}\n\n{options}\n", amends(v, Some(sum)))
    }

    #[test]
    fn a_runner_version_set_in_the_config_moves_with_the_other_pins() {
        let cases = [
            (
                "options {\n  runnerVersion = \"0.1.0\"\n}",
                "options {\n  runnerVersion = \"0.2.0\"\n}",
            ),
            // One that had already drifted from the package comes back to it.
            (
                "options { runnerVersion = \"0.0.9\"; skills = false }",
                "options { runnerVersion = \"0.2.0\"; skills = false }",
            ),
            (
                "options { runnerVersion=\"0.1.0\"}",
                "options { runnerVersion=\"0.2.0\"}",
            ),
            (
                "options {\n  runnerVersion =\n    \"0.1.0\" // why\n}",
                "options {\n  runnerVersion =\n    \"0.2.0\" // why\n}",
            ),
            (
                "options {\r\n  runnerVersion = \"0.1.0\"\r\n}",
                "options {\r\n  runnerVersion = \"0.2.0\"\r\n}",
            ),
            (
                "options {\n  runnerVersion = \"0.1.0\" /* why */\n}",
                "options {\n  runnerVersion = \"0.2.0\" /* why */\n}",
            ),
            (
                "a { runnerVersion = \"0.1.0-rc.10\" }\nb { runnerVersion = \"0.1.0\" }",
                "a { runnerVersion = \"0.2.0\" }\nb { runnerVersion = \"0.2.0\" }",
            ),
        ];
        for (before, after) in cases {
            let dir = tempfile::tempdir().unwrap();
            put(
                dir.path(),
                "scaffold.pkl",
                &with_options("0.1.0", &h('a'), before),
            );
            put(
                dir.path(),
                MISE_CONFIG,
                &format!("[tools]\n\"{RUNNER_TOOL}\" = \"0.1.0\"\n"),
            );
            write(dir.path(), "0.2.0", &h('b')).unwrap();
            assert_eq!(
                get(dir.path(), "scaffold.pkl"),
                with_options("0.2.0", &h('b'), after),
                "{before}"
            );
        }
    }

    #[test]
    fn a_runner_version_that_is_not_set_leaves_the_text_as_it_is() {
        for text in [
            "options { runnerVersion = null }",
            "options {\n  // runnerVersion = \"0.1.0\"\n}",
            "note = \"runnerVersion = \\\"0.1.0\\\"\"",
            "options { myrunnerVersion = \"0.1.0\" }",
            "options {}",
        ] {
            assert_eq!(
                runner_options(text, "scaffold.pkl").unwrap(),
                Vec::<String>::new(),
                "{text}"
            );
        }
    }

    #[test]
    fn a_runner_version_that_is_an_expression_is_refused_by_its_line_and_nothing_is_written() {
        for value in [
            "read(\"env:RUNNER\")",
            "\"0.1.\\(patch)\"",
            "\"0.1\" + \".0\"",
            "#\"0.1.0\"#",
            "\"\"\"\n0.1.0\n\"\"\"",
            "nullable",
        ] {
            let dir = tempfile::tempdir().unwrap();
            let pkl = with_options(
                "0.1.0",
                &h('a'),
                &format!("options {{\n  runnerVersion = {value}\n}}"),
            );
            let mise = format!("[tools]\n\"{RUNNER_TOOL}\" = \"0.1.0\"\n");
            put(dir.path(), "scaffold.pkl", &pkl);
            put(dir.path(), MISE_CONFIG, &mise);
            let message = write(dir.path(), "0.2.0", &h('b')).unwrap_err().to_string();
            assert!(
                message.starts_with("scaffold.pkl:4: runnerVersion is an expression"),
                "{value}: {message}"
            );
            assert_eq!(get(dir.path(), "scaffold.pkl"), pkl);
            assert_eq!(get(dir.path(), MISE_CONFIG), mise);
        }
    }

    #[test]
    fn moving_imports_refuses_what_write_pins_refuses() {
        let text = import("0.1.0", "Config.pkl", None);
        assert_eq!(
            moved_imports(&text, &next("banana", &h('c')))
                .unwrap_err()
                .to_string(),
            "\"banana\" is not a version"
        );
        assert_eq!(
            moved_imports(&text, &next("0.2.0", "abc"))
                .unwrap_err()
                .to_string(),
            "the checksum is not 64 hex characters"
        );
    }

    #[test]
    fn an_error_keeps_the_cause_it_has_as_its_source() {
        use std::error::Error as _;
        let read = PinError::Read {
            file: "f".to_owned(),
            source: std::io::Error::other("denied"),
        };
        assert_eq!(read.source().unwrap().to_string(), "denied");
        let version = PinError::Version(NotAVersion {
            text: "x".to_owned(),
        });
        assert_eq!(version.source().unwrap().to_string(), version.to_string());
        assert!(PinError::NoRunnerEntry.source().is_none());
    }
}
