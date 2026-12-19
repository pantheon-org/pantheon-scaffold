//! The `options.dependencyDashboard` change (#435, [ADR-0053](../../../docs/adr/0053-run-renovate-in-full-mode-and-pin-its-dashboard.md)):
//! the renovate builtin now renders `"mode": "full"` and, unless the option is false, a pinned and labelled Dependency Dashboard.
//! An unset option warns in `render` and `upgrade` wherever Renovate renders, and `upgrade` writes `dependencyDashboard = false`
//! into such a config so an existing consumer keeps no dashboard keys. Full mode reaches it either way; the notice says so.
//!
//! The option is found and written the way `releaseAutomerge` is (`release_automerge`): the config text with its comments and
//! string literals masked.

use std::path::Path;

use crate::release_automerge::{pinned_line, sets_option};
use crate::renovate_move::RENDERED;

/// The option, as written in `scaffold.pkl`.
pub const OPTION: &str = "dependencyDashboard";

/// The line that keeps no dashboard keys, written into a config that leaves the option unset.
pub const OLD_LINE: &str = "dependencyDashboard = false";

/// The notice shown by `render` and `upgrade` while a config that renders Renovate leaves the option unset.
pub const NOTICE: &str = "dependencyDashboard is not set in scaffold.pkl: .github/renovate.json5 now runs Renovate in full mode, so a hosted Renovate app that ran this repository in silent mode starts raising update pull requests, and by default it keeps a pinned Dependency Dashboard issue. Set `dependencyDashboard = false` in options to keep no dashboard, and amend \"mode\" in .github/renovate.json5 with a preset (docs/presets.md) to keep silent mode.";

/// Whether the repository at `root` renders Renovate, read from the rendered `.github/renovate.json5`.
pub fn renders_renovate(root: &Path) -> bool {
    root.join(RENDERED).is_file()
}

/// The notice when Renovate renders and `scaffold.pkl`'s text leaves `dependencyDashboard` unset, or `None`.
pub fn notice_if_unset(text: &str, renovate: bool) -> Option<&'static str> {
    (renovate && !sets_option(text, OPTION)).then_some(NOTICE)
}

/// The config text with `dependencyDashboard = false` added to its `options` block, or `None` when it already sets the option.
pub fn pinned(text: &str) -> Option<String> {
    pinned_line(text, OPTION, OLD_LINE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "amends \"pkl/Config.pkl\"\n\noptions {\n  updater = \"renovate\"\n}\n";

    #[test]
    fn an_unset_option_warns_only_where_renovate_renders() {
        assert_eq!(notice_if_unset(HEAD, true), Some(NOTICE));
        assert_eq!(notice_if_unset(HEAD, false), None);
    }

    #[test]
    fn an_explicit_value_is_left_alone_and_does_not_warn() {
        for value in ["true", "false"] {
            let text = HEAD.replace("}\n", &format!("  dependencyDashboard = {value}\n}}\n"));
            assert_eq!(notice_if_unset(&text, true), None, "{value}");
            assert_eq!(pinned(&text), None, "{value}");
        }
    }

    #[test]
    fn a_comment_that_names_the_option_does_not_count_as_setting_it() {
        let text = format!("{HEAD}// dependencyDashboard = true\n");
        assert_eq!(notice_if_unset(&text, true), Some(NOTICE));
    }

    #[test]
    fn the_old_line_is_added_inside_the_options_block() {
        assert_eq!(
            pinned(HEAD).as_deref(),
            Some(
                "amends \"pkl/Config.pkl\"\n\noptions {\n  updater = \"renovate\"\n  dependencyDashboard = false\n}\n"
            )
        );
    }

    #[test]
    fn renovate_renders_where_the_rendered_file_exists() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!renders_renovate(dir.path()));
        std::fs::create_dir_all(dir.path().join(".github")).unwrap();
        std::fs::write(dir.path().join(RENDERED), "{}\n").unwrap();
        assert!(renders_renovate(dir.path()));
    }
}
