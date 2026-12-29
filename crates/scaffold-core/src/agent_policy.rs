//! A scaffold config the agent policy does not flag (#959). The `agent-policy` Builtin seeds `.scaffold/agent-policy.conf`, and a
//! seed is never written over, so a policy rendered before a config path was added to it lets a change to that config through.
//! `check`, `render` and `doctor` warn, and `check --strict` fails.

use std::path::Path;

use regex::Regex;

use crate::contract::Contract;
use crate::layout::present;

/// The policy the Builtin seeds, which the repository then owns.
pub const POLICY: &str = ".scaffold/agent-policy.conf";

/// Whether a `path` line of `policy` flags a change to `file`, read as `check-agent-policy.sh` reads it: one `<key> <value>` per
/// line, and the value a shell glob whose `*` also matches `/`.
#[must_use]
pub fn flags(policy: &str, file: &str) -> bool {
    policy
        .lines()
        .filter_map(|line| line.trim_end_matches('\r').strip_prefix("path "))
        .any(|glob| matches(glob, file))
}

/// `[[ $file == $glob ]]` of bash, for `*`, `?`, a `[...]` set and a `\` escape.
fn matches(glob: &str, file: &str) -> bool {
    Regex::new(&format!("(?s)^{}$", pattern(glob))).is_ok_and(|regex| regex.is_match(file))
}

/// The regular expression of a shell glob.
fn pattern(glob: &str) -> String {
    let mut out = String::new();
    let mut rest = glob;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        match c {
            '*' => out.push_str(".*"),
            '?' => out.push('.'),
            '\\' => {
                let escaped = rest.chars().next().unwrap_or('\\');
                rest = rest.get(escaped.len_utf8()..).unwrap_or_default();
                out.push_str(&regex::escape(escaped.encode_utf8(&mut [0; 4])));
            }
            '[' => match set(rest) {
                Some((class, after)) => {
                    out.push_str(&class);
                    rest = after;
                }
                None => out.push_str("\\["),
            },
            other => out.push_str(&regex::escape(other.encode_utf8(&mut [0; 4]))),
        }
    }
    out
}

/// The class of a `[...]` set and the text after it, given the text after its `[`. `None` when nothing closes it, which leaves the `[`
/// a literal. A `]` first in the set is a member of it, and a `!` or `^` before it negates the set.
fn set(after_open: &str) -> Option<(String, &str)> {
    let (negated, body) = match after_open.strip_prefix(['!', '^']) {
        Some(body) => ("^", body),
        None => ("", after_open),
    };
    let first = body.chars().next()?.len_utf8();
    let end = first + body.get(first..)?.find(']')?;
    let members: String = body[..end]
        .chars()
        .map(|c| match c {
            '\\' | '[' | ']' | '&' | '~' | '^' => format!("\\{c}"),
            other => other.to_string(),
        })
        .collect();
    Some((format!("[{negated}{members}]"), &body[end + 1..]))
}

/// One warning per scaffold config in `root` that the policy on disk does not flag, with the line to add. Nothing when the contract
/// seeds no policy (the Builtin is off) or the repository has none yet, as the seed a render writes flags every config.
#[must_use]
pub fn warnings(contract: &Contract, root: &Path) -> Vec<String> {
    if !contract.files.iter().any(|f| f.path == POLICY) {
        return Vec::new();
    }
    let Ok(policy) = std::fs::read_to_string(root.join(POLICY)) else {
        return Vec::new();
    };
    present(root)
        .into_iter()
        .filter(|config| !flags(&policy, config))
        .map(|config| {
            format!(
                "{POLICY} does not flag {config}, so a pull request can change the scaffold config without the Agent Policy check holding it. Fix: add the line `path {config}` to {POLICY} and merge it"
            )
        })
        .collect()
}

/// The error `check --strict` ends with while there is a warning.
#[must_use]
pub fn strict_error(strict: bool, warnings: &[String]) -> Option<&'static str> {
    (strict && !warnings.is_empty()).then_some(
        "error: --strict: the agent policy does not flag the scaffold config, so `check` fails",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{contract_of, put, seed};

    fn contract() -> Contract {
        contract_of(vec![seed(POLICY, "path .scaffold.pkl\n")])
    }

    #[test]
    fn a_path_line_flags_as_the_script_reads_it() {
        for (glob, file) in [
            (".scaffold.pkl", ".scaffold.pkl"),
            (".scaffold/*", ".scaffold/config.pkl"),
            ("*.pkl", ".scaffold/config.pkl"),
            ("*", "scaffold.pkl"),
            ("?scaffold.pkl", ".scaffold.pkl"),
            ("[.]scaffold.pkl", ".scaffold.pkl"),
            ("[!x]scaffold.pkl", ".scaffold.pkl"),
            ("[xy.]scaffold.pkl", ".scaffold.pkl"),
            (".scaffold.[a-z]kl", ".scaffold.pkl"),
            ("\\.scaffold.pkl", ".scaffold.pkl"),
            (".scaffold.pkl\r", ".scaffold.pkl"),
        ] {
            assert!(flags(&format!("path {glob}\n"), file), "{glob} {file}");
        }
    }

    #[test]
    fn what_the_script_does_not_flag_is_not_flagged() {
        for line in [
            "path scaffold.pkl",
            "path .scaffold",
            "path .scaffold.pkl ",
            "path  .scaffold.pkl",
            "path ?.scaffold.pkl",
            "path [!.]scaffold.pkl",
            "path [.scaffold.pkl",
            "skip .scaffold.pkl",
            "# path .scaffold.pkl",
            "path .scaffold_pkl",
        ] {
            assert!(!flags(&format!("{line}\n"), ".scaffold.pkl"), "{line}");
        }
    }

    #[test]
    fn a_config_the_policy_does_not_flag_is_named_with_the_line_to_add() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ".scaffold.pkl", "x");
        put(dir.path(), POLICY, "path scaffold.pkl\npath .scaffold/*\n");
        let found = warnings(&contract(), dir.path());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains("does not flag .scaffold.pkl"),
            "{found:?}"
        );
        assert!(found[0].contains("`path .scaffold.pkl`"), "{found:?}");
    }

    #[test]
    fn a_flagged_config_a_missing_policy_and_a_builtin_left_out_give_no_warning() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ".scaffold.pkl", "x");
        assert!(
            warnings(&contract(), dir.path()).is_empty(),
            "no policy yet"
        );
        put(dir.path(), POLICY, "path .scaffold.pkl\n");
        assert!(warnings(&contract(), dir.path()).is_empty(), "flagged");
        put(dir.path(), POLICY, "path other\n");
        assert!(warnings(&contract_of(Vec::new()), dir.path()).is_empty());
    }

    #[test]
    fn only_strict_with_a_warning_is_an_error() {
        let warning = vec!["x".to_owned()];
        assert!(strict_error(true, &warning).is_some());
        assert!(strict_error(false, &warning).is_none());
        assert!(strict_error(true, &[]).is_none());
    }
}
