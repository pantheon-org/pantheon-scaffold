//! Moving a consumer's retired layout to the `.scaffold` one
//! ([ADR-0062](../../../docs/adr/0062-keep-a-consumers-scaffold-files-under-scaffold-and-move-them-on-render.md)): the root
//! `scaffold.pkl` to `.scaffold/config.pkl` and the root `presets/` to `.scaffold/presets/`, with `git mv`, before `render`
//! evaluates the config. The manifest moves by itself when the render writes it (`apply`). The package's own
//! repository is never moved (ADR-0064); the caller checks that.

use std::path::Path;

use crate::guard::{git, render_move_guard};

/// The retired config, at the root.
pub const RETIRED_CONFIG: &str = "scaffold.pkl";
/// Where the retired config moves.
pub const NEW_CONFIG: &str = ".scaffold/config.pkl";
/// The retired Presets directory, at the root.
pub const RETIRED_PRESETS: &str = "presets";
/// Where the retired Presets move.
pub const NEW_PRESETS: &str = ".scaffold/presets";

/// One path to move, relative to the root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Move {
    pub from: &'static str,
    pub to: &'static str,
}

/// A retired path that is still in a consumer's root, with the path that replaces it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retired {
    pub path: &'static str,
    pub replacement: &'static str,
}

impl Retired {
    /// The warning `render`, `check` and `upgrade` print for it: the old path, the new one, why it matters and the command.
    #[must_use]
    pub fn warning(self) -> String {
        format!(
            "{} is retired (ADR-0062): it belongs at {}, and check fails while it is here. Run `pantheon-scaffold render` from a clean git tree to move it, then commit the move",
            self.path, self.replacement
        )
    }
}

/// The retired paths a root still holds, in a fixed order: the config, the Presets folder, the manifest.
#[must_use]
pub fn retired(root: &Path) -> Vec<Retired> {
    let mut found = Vec::new();
    if root.join(RETIRED_CONFIG).is_file() {
        found.push(Retired {
            path: RETIRED_CONFIG,
            replacement: NEW_CONFIG,
        });
    }
    if root.join(RETIRED_PRESETS).is_dir() {
        found.push(Retired {
            path: "presets/",
            replacement: ".scaffold/presets/",
        });
    }
    if root.join(crate::manifest::OLD_MANIFEST_PATH).is_file() {
        found.push(Retired {
            path: crate::manifest::OLD_MANIFEST_PATH,
            replacement: crate::manifest::MANIFEST_PATH,
        });
    }
    found
}

/// What `render` should do about the layout of a root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// Nothing at a retired path.
    Nothing,
    /// These retired paths move.
    Moves(Vec<Move>),
    /// A retired path and the place it moves to both exist; merging them is the owner's call.
    Both(Vec<String>),
}

/// The moves a root needs: the retired config and Presets that are there, unless their new place is taken.
#[must_use]
pub fn plan(root: &Path) -> Plan {
    let mut moves = Vec::new();
    let mut both = Vec::new();
    if root.join(RETIRED_CONFIG).is_file() {
        match [NEW_CONFIG, ".scaffold.pkl"]
            .into_iter()
            .find(|taken| root.join(taken).exists())
        {
            Some(taken) => both.push(format!(
                "{RETIRED_CONFIG} and {taken} both exist: keep one config and delete the other, then render again"
            )),
            None => moves.push(Move {
                from: RETIRED_CONFIG,
                to: NEW_CONFIG,
            }),
        }
    }
    if root.join(RETIRED_PRESETS).is_dir() {
        if root.join(NEW_PRESETS).exists() {
            both.push(format!(
                "{RETIRED_PRESETS}/ and {NEW_PRESETS}/ both exist: move what {RETIRED_PRESETS}/ holds into {NEW_PRESETS}/ and delete {RETIRED_PRESETS}/, then render again"
            ));
        } else {
            moves.push(Move {
                from: RETIRED_PRESETS,
                to: NEW_PRESETS,
            });
        }
    }
    match (both.is_empty(), moves.is_empty()) {
        (false, _) => Plan::Both(both),
        (true, true) => Plan::Nothing,
        (true, false) => Plan::Moves(moves),
    }
}

/// Why the moves did not happen.
#[derive(Debug)]
pub enum RelocateError {
    /// The move guard refused: the reasons, one per line. Nothing was moved.
    Guarded(Vec<String>),
    /// `.scaffold/` could not be made.
    Folder(std::io::Error),
    /// `git mv` failed part-way.
    GitMove { from: String, to: String },
    /// A file whose imports had to be rewritten could not be read or written.
    File {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
}

impl std::fmt::Display for RelocateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Guarded(reasons) => f.write_str(&reasons.join("\n")),
            Self::Folder(cause) => write!(f, ".scaffold: {cause}"),
            Self::GitMove { from, to } => write!(f, "git mv {from} {to} failed"),
            Self::File { path, source } => write!(f, "{}: {source}", path.display()),
        }
    }
}

impl std::error::Error for RelocateError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Folder(cause) => Some(cause),
            Self::File { source, .. } => Some(source),
            Self::Guarded(_) | Self::GitMove { .. } => None,
        }
    }
}

/// Moves each path with `git mv` and rewrites the imports the move breaks. `config` is the config's path relative to the root
/// before the move; the result is its path after.
///
/// # Errors
/// Returns [`RelocateError::Guarded`] when the move guard refuses (nothing is moved), and another variant when a `git mv` or a
/// rewrite fails.
pub fn relocate(root: &Path, moves: &[Move], config: &str) -> Result<String, RelocateError> {
    let from: Vec<&str> = moves.iter().map(|m| m.from).collect();
    let refused = render_move_guard(root, &from);
    if !refused.is_empty() {
        return Err(RelocateError::Guarded(refused));
    }
    std::fs::create_dir_all(root.join(".scaffold")).map_err(RelocateError::Folder)?;
    for m in moves {
        git(root, &["mv", m.from, m.to]).ok_or_else(|| RelocateError::GitMove {
            from: m.from.to_owned(),
            to: m.to.to_owned(),
        })?;
    }
    let moved = moves.iter().find(|m| m.from == config);
    let presets_moved = moves.iter().any(|m| m.from == RETIRED_PRESETS);
    let new_config = moved.map_or(config, |m| m.to).to_owned();
    if presets_moved {
        for preset in crate::presets::files(&root.join(".scaffold")) {
            rewrite(&root.join(".scaffold").join(&preset), one_level_deeper)?;
        }
    }
    let config_path = root.join(&new_config);
    if moved.is_some() {
        rewrite(&config_path, from_scaffold_folder)?;
        replace_in(&config_path, "\".scaffold/presets/", "\"presets/")?;
    } else if presets_moved && !new_config.starts_with(".scaffold/") {
        rewrite_presets_paths(&config_path)?;
    }
    Ok(new_config)
}

/// An import of a config that moved from the root into `.scaffold/`: a `.scaffold/` path drops that folder, a `presets/` path
/// stays (it is `.scaffold/presets/` from there), and any other relative path goes one folder up.
fn from_scaffold_folder(target: &str) -> Option<String> {
    if let Some(inside) = target.strip_prefix(".scaffold/") {
        return Some(inside.to_owned());
    }
    if target.starts_with("presets/") {
        return None;
    }
    relative(target).map(|t| format!("../{t}"))
}

/// A relative import one folder deeper: `../pkl/Steps.pkl` becomes `../../pkl/Steps.pkl`. A sibling import stays.
fn one_level_deeper(target: &str) -> Option<String> {
    target.starts_with("../").then(|| format!("../{target}"))
}

/// The target when it is a relative path, `None` for a URI or an absolute path.
fn relative(target: &str) -> Option<&str> {
    (!target.contains("://") && !target.starts_with('/')).then_some(target)
}

/// Rewrites the quoted target of each `amends`, `extends`, `import` and `import*` line of the file with `change`; a target
/// `change` returns `None` for stays.
fn rewrite(path: &Path, change: impl Fn(&str) -> Option<String>) -> Result<(), RelocateError> {
    let failed = |source| RelocateError::File {
        path: path.to_owned(),
        source,
    };
    let text = std::fs::read_to_string(path).map_err(failed)?;
    let rewritten = rewrite_text(&text, change);
    if rewritten != text {
        crate::atomic::write(path, rewritten).map_err(failed)?;
    }
    Ok(())
}

/// Points every `amends`, `extends` and `import` of `from` in the file at `to` (ADR-0074), when the file is there.
pub(crate) fn rewrite_import(path: &Path, from: &str, to: &str) -> Result<(), RelocateError> {
    if !path.is_file() {
        return Ok(());
    }
    rewrite(path, |target| (target == from).then(|| to.to_owned()))
}

/// What [`rewrite_import`] makes of `text`.
pub(crate) fn text_with_import(text: &str, from: &str, to: &str) -> String {
    rewrite_text(text, |target| (target == from).then(|| to.to_owned()))
}

fn rewrite_text(text: &str, change: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        out.push_str(&rewrite_line(line, &change).unwrap_or_else(|| line.to_owned()));
    }
    out
}

fn rewrite_line(line: &str, change: &impl Fn(&str) -> Option<String>) -> Option<String> {
    let indent = line.len() - line.trim_start().len();
    let rest = &line[indent..];
    let keyword = ["amends \"", "extends \"", "import \"", "import* \""]
        .into_iter()
        .find(|k| rest.starts_with(k))?;
    let after = &rest[keyword.len()..];
    let (target, tail) = after.split_once('"')?;
    let new = change(target)?;
    Some(format!("{}{keyword}{new}\"{tail}", &line[..indent]))
}

/// For a root config whose Presets moved: every `"presets/` string, in its imports and its `presets { }` list, becomes
/// `".scaffold/presets/`.
fn rewrite_presets_paths(path: &Path) -> Result<(), RelocateError> {
    replace_in(path, "\"presets/", "\".scaffold/presets/")
}

/// Replaces every `from` in the file with `to`, writing only when something changed.
fn replace_in(path: &Path, from: &str, to: &str) -> Result<(), RelocateError> {
    let failed = |source| RelocateError::File {
        path: path.to_owned(),
        source,
    };
    let text = std::fs::read_to_string(path).map_err(failed)?;
    let rewritten = text.replace(from, to);
    if rewritten == text {
        return Ok(());
    }
    crate::atomic::write(path, rewritten).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{git_repo, put};

    fn get(root: &Path, rel: &str) -> String {
        std::fs::read_to_string(root.join(rel)).unwrap()
    }

    const CONFIG: &str = "amends \"package://example.com/p@1.0.0#/Config.pkl\"\nimport \"presets/ci.pkl\" as ci\nimport \"helpers/x.pkl\"\n\npresets { \"presets/ci.pkl\" }\n";
    const PRESET: &str = "import \"../pkl/Steps.pkl\"\nimport \"sibling.pkl\"\nimport \"package://example.com/p@1.0.0#/Workflows.pkl\"\n\nfunction f() = 1\n";

    #[test]
    fn each_retired_path_still_there_is_named_with_its_replacement() {
        let dir = tempfile::tempdir().unwrap();
        assert!(retired(dir.path()).is_empty());
        put(dir.path(), "scaffold.pkl", "x");
        put(dir.path(), "presets/a.pkl", "x");
        put(dir.path(), ".pkl-gen/manifest.json", "{}");
        let found = retired(dir.path());
        let paths: Vec<_> = found.iter().map(|r| (r.path, r.replacement)).collect();
        assert_eq!(
            paths,
            [
                ("scaffold.pkl", ".scaffold/config.pkl"),
                ("presets/", ".scaffold/presets/"),
                (".pkl-gen/manifest.json", ".scaffold/manifest.json"),
            ]
        );
        assert_eq!(
            found[0].warning(),
            "scaffold.pkl is retired (ADR-0062): it belongs at .scaffold/config.pkl, and check fails while it is here. Run `pantheon-scaffold render` from a clean git tree to move it, then commit the move"
        );
    }

    #[test]
    fn a_file_named_presets_is_not_the_retired_folder() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "presets", "x");
        assert!(retired(dir.path()).is_empty());
    }

    #[test]
    fn a_root_on_the_new_layout_needs_nothing() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ".scaffold/config.pkl", "x");
        put(dir.path(), ".scaffold/presets/a.pkl", "x");
        assert_eq!(plan(dir.path()), Plan::Nothing);
    }

    #[test]
    fn the_retired_config_and_presets_are_planned_to_move() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "scaffold.pkl", "x");
        put(dir.path(), "presets/a.pkl", "x");
        assert_eq!(
            plan(dir.path()),
            Plan::Moves(vec![
                Move {
                    from: "scaffold.pkl",
                    to: ".scaffold/config.pkl"
                },
                Move {
                    from: "presets",
                    to: ".scaffold/presets"
                },
            ])
        );
    }

    #[test]
    fn a_retired_path_whose_new_place_is_taken_is_both_and_names_the_two() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "scaffold.pkl", "x");
        put(dir.path(), ".scaffold/config.pkl", "x");
        put(dir.path(), "presets/a.pkl", "x");
        put(dir.path(), ".scaffold/presets/b.pkl", "x");
        assert_eq!(
            plan(dir.path()),
            Plan::Both(vec![
                "scaffold.pkl and .scaffold/config.pkl both exist: keep one config and delete the other, then render again".to_owned(),
                "presets/ and .scaffold/presets/ both exist: move what presets/ holds into .scaffold/presets/ and delete presets/, then render again".to_owned(),
            ])
        );
        let other = tempfile::tempdir().unwrap();
        put(other.path(), "scaffold.pkl", "x");
        put(other.path(), ".scaffold.pkl", "x");
        assert!(matches!(plan(other.path()), Plan::Both(_)));
    }

    #[test]
    fn moving_both_keeps_the_presets_paths_and_deepens_the_other_relative_imports() {
        let repo = git_repo(&[("scaffold.pkl", CONFIG), ("presets/ci.pkl", PRESET)]);
        let Plan::Moves(moves) = plan(&repo.root) else {
            panic!("a move is planned")
        };
        assert_eq!(
            relocate(&repo.root, &moves, "scaffold.pkl").unwrap(),
            ".scaffold/config.pkl"
        );
        assert!(!repo.root.join("scaffold.pkl").exists() && !repo.root.join("presets").exists());
        assert_eq!(
            get(&repo.root, ".scaffold/config.pkl"),
            "amends \"package://example.com/p@1.0.0#/Config.pkl\"\nimport \"presets/ci.pkl\" as ci\nimport \"../helpers/x.pkl\"\n\npresets { \"presets/ci.pkl\" }\n"
        );
        assert_eq!(
            get(&repo.root, ".scaffold/presets/ci.pkl"),
            "import \"../../pkl/Steps.pkl\"\nimport \"sibling.pkl\"\nimport \"package://example.com/p@1.0.0#/Workflows.pkl\"\n\nfunction f() = 1\n"
        );
        let status = crate::testutil::git(&repo.root, &["status", "--porcelain"]);
        assert!(
            status.contains("scaffold.pkl -> .scaffold/config.pkl"),
            "{status}"
        );
    }

    #[test]
    fn moving_only_the_presets_points_a_root_config_at_their_new_place() {
        let repo = git_repo(&[(".scaffold.pkl", CONFIG), ("presets/ci.pkl", PRESET)]);
        let Plan::Moves(moves) = plan(&repo.root) else {
            panic!("a move is planned")
        };
        assert_eq!(
            relocate(&repo.root, &moves, ".scaffold.pkl").unwrap(),
            ".scaffold.pkl"
        );
        assert_eq!(
            get(&repo.root, ".scaffold.pkl"),
            "amends \"package://example.com/p@1.0.0#/Config.pkl\"\nimport \".scaffold/presets/ci.pkl\" as ci\nimport \"helpers/x.pkl\"\n\npresets { \".scaffold/presets/ci.pkl\" }\n"
        );
    }

    #[test]
    fn a_root_config_whose_presets_are_already_in_scaffold_lists_them_from_its_new_folder() {
        let config = "import \".scaffold/presets/ci.pkl\" as ci\n\npresets { \".scaffold/presets/ci.pkl\" }\n";
        let repo = git_repo(&[
            ("scaffold.pkl", config),
            (".scaffold/presets/ci.pkl", PRESET),
        ]);
        let Plan::Moves(moves) = plan(&repo.root) else {
            panic!("a move is planned")
        };
        assert_eq!(
            moves,
            [Move {
                from: RETIRED_CONFIG,
                to: NEW_CONFIG
            }]
        );
        relocate(&repo.root, &moves, "scaffold.pkl").unwrap();
        assert_eq!(
            get(&repo.root, ".scaffold/config.pkl"),
            "import \"presets/ci.pkl\" as ci\n\npresets { \"presets/ci.pkl\" }\n"
        );
        assert_eq!(
            get(&repo.root, ".scaffold/presets/ci.pkl"),
            PRESET,
            "a Preset that did not move is left alone"
        );
    }

    #[test]
    fn a_config_already_in_scaffold_is_left_alone_when_only_the_presets_move() {
        let repo = git_repo(&[(".scaffold/config.pkl", CONFIG), ("presets/ci.pkl", PRESET)]);
        let Plan::Moves(moves) = plan(&repo.root) else {
            panic!("a move is planned")
        };
        assert_eq!(
            relocate(&repo.root, &moves, ".scaffold/config.pkl").unwrap(),
            ".scaffold/config.pkl"
        );
        assert_eq!(get(&repo.root, ".scaffold/config.pkl"), CONFIG);
    }

    #[test]
    fn a_rendered_config_that_is_not_the_moved_one_keeps_its_path_and_text() {
        let repo = git_repo(&[("scaffold.pkl", CONFIG), ("ci/other.pkl", CONFIG)]);
        let Plan::Moves(moves) = plan(&repo.root) else {
            panic!("a move is planned")
        };
        assert_eq!(
            relocate(&repo.root, &moves, "ci/other.pkl").unwrap(),
            "ci/other.pkl"
        );
        assert_eq!(get(&repo.root, "ci/other.pkl"), CONFIG);
        assert!(repo.root.join(".scaffold/config.pkl").exists());
    }

    #[test]
    fn a_dirty_tree_is_refused_and_nothing_moves() {
        let repo = git_repo(&[("scaffold.pkl", CONFIG)]);
        put(&repo.root, "scaffold.pkl", "edited\n");
        let Plan::Moves(moves) = plan(&repo.root) else {
            panic!("a move is planned")
        };
        let error = relocate(&repo.root, &moves, "scaffold.pkl").unwrap_err();
        assert!(matches!(error, RelocateError::Guarded(_)), "{error}");
        assert!(repo.root.join("scaffold.pkl").exists());
        assert!(!repo.root.join(".scaffold").exists());
    }

    #[test]
    fn outside_git_nothing_moves() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "scaffold.pkl", CONFIG);
        let moves = [Move {
            from: RETIRED_CONFIG,
            to: NEW_CONFIG,
        }];
        let error = relocate(dir.path(), &moves, "scaffold.pkl").unwrap_err();
        assert!(
            error.to_string().starts_with("not a git repository"),
            "{error}"
        );
        assert!(dir.path().join("scaffold.pkl").exists());
    }

    #[test]
    fn a_line_that_is_not_an_import_is_left_alone() {
        let text = "// import \"../x.pkl\"\nname = \"../y\"\n  import \"../z.pkl\"\n";
        assert_eq!(
            rewrite_text(text, one_level_deeper),
            "// import \"../x.pkl\"\nname = \"../y\"\n  import \"../../z.pkl\"\n"
        );
    }

    #[test]
    fn an_error_keeps_the_cause_it_has_as_its_source() {
        use std::error::Error as _;
        let denied = || std::io::Error::other("denied");
        let folder = RelocateError::Folder(denied());
        assert_eq!(folder.to_string(), ".scaffold: denied");
        assert_eq!(folder.source().unwrap().to_string(), "denied");
        let file = RelocateError::File {
            path: "a.pkl".into(),
            source: denied(),
        };
        assert_eq!(file.to_string(), "a.pkl: denied");
        assert_eq!(file.source().unwrap().to_string(), "denied");
        assert!(RelocateError::Guarded(vec![]).source().is_none());
    }
}
