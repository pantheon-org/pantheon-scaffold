//! The policy of the `agent-policy` Builtin that does not flag the repository's own scaffold config (#959,
//! [ADR-0098](../../../docs/adr/0098-warn-about-an-agent-policy-that-does-not-flag-the-scaffold-config.md)). The policy is a seed, so a
//! line the package adds never reaches a repository that already has the file. The runner names the line to add and never writes it.

use std::path::Path;

use crate::contract::Contract;
use crate::layout::present;
use crate::paths::resolve_inside;

/// The policy file. The contract holds it when `options.agentPolicy` is on.
const POLICY: &str = ".scaffold/agent-policy.conf";

/// Whether a `path` line of `policy` matches `path`, read as `check-agent-policy.sh` reads it: bytes, one `<key> <value>` a line, and
/// the value is everything after the first space.
fn flags(policy: &[u8], path: &str) -> bool {
    policy
        .split(|byte| *byte == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line))
        .filter_map(|line| line.strip_prefix(b"path "))
        .any(|glob| matches(glob, path.as_bytes()))
}

/// Whether the bash pattern `glob` matches the whole of `text`, as `[[ $text == $glob ]]` does: `*` and `?` also match `/`. Extended
/// globs (`@(a|b)`) and named classes (`[[:alpha:]]`) are not read.
fn matches(glob: &[u8], text: &[u8]) -> bool {
    match glob {
        [] => text.is_empty(),
        [b'*', b'*', ..] => matches(&glob[1..], text),
        [b'*', rest @ ..] => (0..=text.len()).any(|at| matches(rest, &text[at..])),
        [b'?', rest @ ..] => text
            .split_first()
            .is_some_and(|(_, tail)| matches(rest, tail)),
        [b'\\', literal, rest @ ..] => starts(*literal, rest, text),
        [first, rest @ ..] => {
            let set = if *first == b'[' { bracket(rest) } else { None };
            match set {
                Some((set, rest)) => text
                    .split_first()
                    .is_some_and(|(byte, tail)| set.holds(*byte) && matches(rest, tail)),
                None => starts(*first, rest, text),
            }
        }
    }
}

/// Whether `text` is the byte `literal` and then what the pattern `rest` matches.
fn starts(literal: u8, rest: &[u8], text: &[u8]) -> bool {
    text.strip_prefix(&[literal])
        .is_some_and(|tail| matches(rest, tail))
}

/// A `[...]` of a pattern.
struct Set<'a> {
    negated: bool,
    members: &'a [u8],
}

impl Set<'_> {
    fn holds(&self, byte: u8) -> bool {
        let mut members = self.members;
        let mut found = false;
        while let [first, tail @ ..] = members {
            members = if let [b'-', last, after @ ..] = tail {
                found |= (*first..=*last).contains(&byte);
                after
            } else {
                found |= *first == byte;
                tail
            };
        }
        found != self.negated
    }
}

/// The set that starts after a `[`, and the pattern after its `]`, or `None` when nothing closes it. A `]` that comes first is a member.
fn bracket(rest: &[u8]) -> Option<(Set<'_>, &[u8])> {
    let negated = matches!(rest.first(), Some(b'!' | b'^'));
    let body = &rest[usize::from(negated)..];
    let end = 1 + body.iter().skip(1).position(|byte| *byte == b']')?;
    Some((
        Set {
            negated,
            members: &body[..end],
        },
        &body[end + 1..],
    ))
}

/// One warning for each scaffold config in `root` that the policy on disk does not flag, with the line to add. Nothing when the contract
/// does not hold the policy, or the repository has none yet.
pub fn warnings(contract: &Contract, root: &Path) -> Vec<String> {
    if !contract.files.iter().any(|f| f.path == POLICY) {
        return Vec::new();
    }
    let Some(policy) = resolve_inside(root, POLICY)
        .ok()
        .and_then(|path| std::fs::read(path).ok())
    else {
        return Vec::new();
    };
    present(root)
        .into_iter()
        .filter(|config| !flags(&policy, config))
        .map(|config| {
            format!(
                "{POLICY} does not flag {config}, this repository's scaffold config, so the Agent Policy check does not hold a pull request for changing it. Add this line to {POLICY}: `path {config}`"
            )
        })
        .collect()
}

/// The error `check --strict` ends with while there is a warning. It carries the line to add, because a CI comment may show only the error.
pub fn strict_error(strict: bool, found: &[String]) -> Option<String> {
    found
        .first()
        .filter(|_| strict)
        .map(|text| format!("error: --strict: {text}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::CONFIG_PATHS;
    use crate::testutil::{contract_of, put, seed};
    use std::process::Command;

    fn with_policy() -> Contract {
        contract_of(vec![seed(POLICY, "path .scaffold/*\n")])
    }

    /// The warnings of a repository whose config is at `config` and whose policy is `policy`.
    fn warned(config: &str, policy: &str) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), config, "x");
        put(dir.path(), POLICY, policy);
        warnings(&with_policy(), dir.path())
    }

    #[test]
    fn a_config_the_policy_does_not_flag_is_named_with_the_line_to_add() {
        assert_eq!(
            warned(".scaffold.pkl", "path .scaffold/*\npath scaffold.pkl\n"),
            [
                ".scaffold/agent-policy.conf does not flag .scaffold.pkl, this repository's scaffold config, so the Agent Policy check does not hold a pull request for changing it. Add this line to .scaffold/agent-policy.conf: `path .scaffold.pkl`"
            ]
        );
    }

    #[test]
    fn the_line_a_warning_names_silences_it_for_every_config_path() {
        for config in CONFIG_PATHS {
            let policy = "path .github/*\n";
            assert_eq!(warned(config, policy).len(), 1, "{config}");
            let fixed = format!("{policy}path {config}\n");
            assert!(warned(config, &fixed).is_empty(), "{config}");
        }
    }

    #[test]
    fn a_config_that_is_not_there_is_not_warned_about() {
        assert!(warned("scaffold.pkl", "path scaffold.pkl\n").is_empty());
    }

    #[test]
    fn a_repository_without_the_builtin_or_without_the_file_is_told_nothing() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ".scaffold.pkl", "x");
        assert!(warnings(&with_policy(), dir.path()).is_empty());
        put(dir.path(), POLICY, "path .github/*\n");
        assert_eq!(warnings(&with_policy(), dir.path()).len(), 1);
        assert!(warnings(&contract_of(Vec::new()), dir.path()).is_empty());
    }

    #[test]
    fn a_policy_that_is_not_utf_8_is_still_read() {
        let policy = b"# caf\xe9\npath .scaffold.pkl\n";
        assert!(flags(policy, ".scaffold.pkl"));
        assert!(!flags(policy, "scaffold.pkl"));
    }

    #[test]
    fn only_path_lines_count_and_they_are_read_as_the_script_reads_them() {
        for line in [
            "path .scaffold.pkl",
            "path .scaffold.pkl\r\n",
            "max-lines 600\npath .scaffold.pkl\noff url",
        ] {
            assert!(flags(line.as_bytes(), ".scaffold.pkl"), "{line:?}");
        }
        for line in [
            "",
            "path ",
            "# path .scaffold.pkl",
            "skip .scaffold.pkl",
            "path  .scaffold.pkl",
            "path .scaffold.pkl ",
            "path .scaffold.pkl # the config",
            " path .scaffold.pkl",
            "path\t.scaffold.pkl",
        ] {
            assert!(!flags(line.as_bytes(), ".scaffold.pkl"), "{line:?}");
        }
    }

    /// `[[ $1 == $2 ]]`, the comparison `check-agent-policy.sh` makes.
    fn bash_matches(glob: &str, path: &str) -> bool {
        Command::new("bash")
            .env("LC_ALL", "C")
            .args(["-c", "[[ $1 == $2 ]]", "bash", path, glob])
            .status()
            .expect("bash runs")
            .success()
    }

    #[test]
    fn a_pattern_matches_what_bash_matches() {
        let globs = [
            "*",
            "**",
            "*.pkl",
            ".scaffold*",
            "*scaffold*",
            "*/config.pkl",
            ".scaffold/*",
            "scaffold.pk",
            "caffold.pkl",
            "*x*",
            "*.pkl*l",
            "?scaffold.pkl",
            ".scaffold.pk?",
            ".scaffold.pkl?",
            ".scaffold?pkl",
            "[.]scaffold.pkl",
            "[a-z]caffold.pkl",
            "[r-t]caffold.pkl",
            "[s-s]caffold.pkl",
            "[t-z]caffold.pkl",
            "[a-r]caffold.pkl",
            "[xs]caffold.pkl",
            "[s-]caffold.pkl",
            "[-s]caffold.pkl",
            "[!s]caffold.pkl",
            "[^s]caffold.pkl",
            "[!a]scaffold.pkl",
            "[]s]caffold.pkl",
            "[!]a]caffold.pkl",
            "[!]s]caffold.pkl",
            "[s",
            "[scaffold.pkl",
            "[]scaffold.pkl",
            ".scaffold[/]config.pkl",
            "\\.scaffold.pkl",
            "\\*scaffold.pkl",
            "scaffold\\.pkl",
        ];
        for glob in globs {
            for path in CONFIG_PATHS {
                let policy = format!("path {glob}\n");
                assert_eq!(
                    flags(policy.as_bytes(), path),
                    bash_matches(glob, path),
                    "{glob} on {path}"
                );
            }
        }
        for (glob, text) in [("[a", "[a"), ("[]", "[]"), ("a[", "a["), ("a[b]", "a")] {
            let policy = format!("path {glob}\n");
            assert_eq!(
                flags(policy.as_bytes(), text),
                bash_matches(glob, text),
                "{glob} on {text}"
            );
        }
    }

    #[test]
    fn strict_turns_the_first_warning_into_an_error_that_carries_it() {
        let found = ["add this".to_owned(), "and this".to_owned()];
        assert_eq!(
            strict_error(true, &found).as_deref(),
            Some("error: --strict: add this")
        );
        assert_eq!(strict_error(false, &found), None);
        assert_eq!(strict_error(true, &[]), None);
    }
}
