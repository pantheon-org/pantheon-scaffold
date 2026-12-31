//! The `options.releaseAutomerge` default change ([ADR-0034](../../../docs/adr/0034-default-release-automerge-to-always.md)):
//! the default is now `always`, an unset option warns in `render` and `upgrade`, and `upgrade` pins an existing config to
//! `variable` so an upgrade never starts merging releases on its own.
//!
//! Options live in `scaffold.pkl`, not in the contract, so the runner reads the config text. Comments and string literals
//! are masked before the text is searched, so a comment or a message that names the option does not count as setting it.

use std::sync::LazyLock;

/// The option, as written in `scaffold.pkl`.
pub const OPTION: &str = "releaseAutomerge";

/// The value that keeps the pre-change behaviour: the Monday schedule only runs when the repository variable is true.
pub const OLD: &str = "variable";

/// The line that keeps the old behaviour, written into a config that leaves the option unset.
pub const OLD_LINE: &str = "releaseAutomerge = \"variable\"";

/// The notice shown by `render` and `upgrade` while a config leaves the option unset.
pub const NOTICE: &str = "releaseAutomerge is not set in scaffold.pkl: its default changed from \"variable\" to \"always\", so the Monday schedule of release-automerge.yml will now merge the release pull request and publish a release without a human. Set `releaseAutomerge = \"variable\"` in options to keep the old behaviour.";

/// The option declaration at the start of a line, with its value object's opening brace found separately.
fn options_decl() -> &'static regex::Regex {
    static RE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?m)^[ \t]*options\b").expect("valid"));
    &RE
}

/// Blanks the byte at `index` unless it ends a line, so the masked text keeps its line structure.
fn blank(out: &mut [u8], index: usize) {
    if !matches!(out[index], b'\n' | b'\r') {
        out[index] = b' ';
    }
}

/// Whether `bytes` holds `first` then `second` at `index`.
fn pair_at(bytes: &[u8], index: usize, first: u8, second: u8) -> bool {
    bytes[index] == first && index + 1 < bytes.len() && bytes[index + 1] == second
}

/// Blanks a `//` comment up to its line end; returns the index of the byte after the blanked text.
fn skip_line_comment(bytes: &[u8], out: &mut [u8], start: usize) -> usize {
    blank(out, start);
    blank(out, start + 1);
    let mut i = start.saturating_add(2);
    while i < bytes.len() && bytes[i] != b'\n' {
        blank(out, i);
        i = i.saturating_add(1);
    }
    i
}

/// Blanks a nested `/* */` comment; returns the index of the byte after it.
fn skip_block_comment(bytes: &[u8], out: &mut [u8], start: usize) -> usize {
    blank(out, start);
    blank(out, start + 1);
    let mut i = start.saturating_add(2);
    let mut depth = 1usize;
    while i < bytes.len() && depth > 0 {
        if pair_at(bytes, i, b'/', b'*') {
            depth = depth.saturating_add(1);
        } else if pair_at(bytes, i, b'*', b'/') {
            depth = depth.saturating_sub(1);
        } else {
            blank(out, i);
            i = i.saturating_add(1);
            continue;
        }
        blank(out, i);
        blank(out, i + 1);
        i = i.saturating_add(2);
    }
    i
}

/// Blanks a `"` string with backslash escapes; returns the index of the byte after it.
fn skip_string(bytes: &[u8], out: &mut [u8], start: usize) -> usize {
    blank(out, start);
    let mut i = start.saturating_add(1);
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            blank(out, i);
            if i + 1 < bytes.len() {
                blank(out, i + 1);
            }
            i = i.saturating_add(2);
        } else if bytes[i] == b'"' {
            blank(out, i);
            return i.saturating_add(1);
        } else {
            blank(out, i);
            i = i.saturating_add(1);
        }
    }
    i
}

/// Whether the `"` at `index` is followed by `hashes` `#` bytes, which closes a raw string with that many.
fn closes_raw(bytes: &[u8], index: usize, hashes: usize) -> bool {
    let mut closing = 0usize;
    while closing < hashes
        && index.saturating_add(1).saturating_add(closing) < bytes.len()
        && bytes[index.saturating_add(1).saturating_add(closing)] == b'#'
    {
        closing = closing.saturating_add(1);
    }
    closing == hashes
}

/// Blanks a `#"..."#` raw string (any number of `#`), or steps over a lone `#`; returns the next index.
fn skip_raw_string(bytes: &[u8], out: &mut [u8], start: usize) -> usize {
    let mut hashes = 0usize;
    while start.saturating_add(hashes) < bytes.len() && bytes[start.saturating_add(hashes)] == b'#'
    {
        hashes = hashes.saturating_add(1);
    }
    if start.saturating_add(hashes) >= bytes.len() || bytes[start.saturating_add(hashes)] != b'"' {
        return start.saturating_add(1);
    }
    for k in start..=start.saturating_add(hashes) {
        blank(out, k);
    }
    let mut i = start.saturating_add(hashes).saturating_add(1);
    while i < bytes.len() {
        if bytes[i] == b'"' && closes_raw(bytes, i, hashes) {
            for k in i..i.saturating_add(1).saturating_add(hashes) {
                blank(out, k);
            }
            return i.saturating_add(1).saturating_add(hashes);
        }
        blank(out, i);
        i = i.saturating_add(1);
    }
    i
}

/// Replaces the bytes of comments and string literals with spaces, keeping newlines and byte offsets. The result is valid
/// UTF-8 and has the same length as `text`.
fn masked(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = bytes.to_vec();
    let mut i = 0;
    while i < bytes.len() {
        let next = if pair_at(bytes, i, b'/', b'/') {
            skip_line_comment(bytes, &mut out, i)
        } else if pair_at(bytes, i, b'/', b'*') {
            skip_block_comment(bytes, &mut out, i)
        } else if bytes[i] == b'"' {
            skip_string(bytes, &mut out, i)
        } else if bytes[i] == b'#' {
            skip_raw_string(bytes, &mut out, i)
        } else {
            i
        };
        // Every step moves forward by at least one byte, so a helper that stops early cannot make this loop forever.
        i = next.max(i.saturating_add(1));
    }
    String::from_utf8(out).expect("masking keeps valid UTF-8")
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Whether `scaffold.pkl`'s text sets `releaseAutomerge` (in `options` or otherwise), ignoring comments and strings.
pub fn sets_release_automerge(text: &str) -> bool {
    sets_option(text, OPTION)
}

/// Whether `scaffold.pkl`'s text assigns `option` (in `options` or otherwise), ignoring comments and strings. Shared with the
/// other options whose default changed (`dependency_dashboard`).
pub(crate) fn sets_option(text: &str, option: &str) -> bool {
    !assigned_values(text, option).is_empty()
}

/// Where each value assigned to `option` starts in a config's text: the offset just after its `=`, ignoring comments and strings.
pub(crate) fn assigned_values(text: &str, option: &str) -> Vec<usize> {
    let masked = masked(text);
    let bytes = masked.as_bytes();
    let mut values = Vec::new();
    let mut from = 0;
    while let Some(offset) = masked[from..].find(option) {
        let start = from.saturating_add(offset);
        let end = start.saturating_add(option.len());
        let before_ok = start == 0 || !is_ident_byte(bytes[start - 1]);
        if before_ok {
            let rest = masked[end..].trim_start_matches(char::is_whitespace);
            if let Some(after_eq) = rest.strip_prefix('=')
                && !after_eq.starts_with('=')
            {
                values.push(masked.len() - after_eq.len());
            }
        }
        from = end;
    }
    values
}

/// Finds the `{ ... }` of the config's `options` block in the masked text: its opening and closing brace offsets.
fn options_braces(masked: &str) -> Option<(usize, usize)> {
    let bytes = masked.as_bytes();
    let declaration = options_decl().find(masked)?;
    let mut p = declaration.end();
    while p < bytes.len() {
        match bytes[p] {
            b'{' => {
                let open = p;
                let mut depth = 0usize;
                for (offset, byte) in bytes[open..].iter().enumerate() {
                    match byte {
                        b'{' => depth = depth.saturating_add(1),
                        b'}' => {
                            depth = depth.saturating_sub(1);
                            if depth == 0 {
                                return Some((open, open.saturating_add(offset)));
                            }
                        }
                        _ => {}
                    }
                }
                return None;
            }
            b'\n' => {
                // A brace on the following line is allowed; anything else means the declaration has no block here.
                let mut q = p;
                while q < bytes.len() && matches!(bytes[q], b' ' | b'\t' | b'\r' | b'\n') {
                    q = q.saturating_add(1);
                }
                if q < bytes.len() && bytes[q] == b'{' {
                    p = q;
                    continue;
                }
                return None;
            }
            b';' | b'}' => return None,
            _ => p = p.saturating_add(1),
        }
    }
    None
}

/// The config text with `releaseAutomerge = "variable"` added to its `options` block, or `None` when the config already sets
/// the option. A config with no `options` block gains one at the end; an existing block keeps its layout.
pub fn pinned(text: &str) -> Option<String> {
    pinned_line(text, OPTION, OLD_LINE)
}

/// The config text with `line` added to its `options` block, or `None` when the config already sets `option`. Shared with the
/// other options whose default changed (`dependency_dashboard`).
pub(crate) fn pinned_line(text: &str, option: &str, line: &str) -> Option<String> {
    if sets_option(text, option) {
        return None;
    }
    let masked = masked(text);
    let Some((open, close)) = options_braces(&masked) else {
        let mut out = text.to_owned();
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&format!("\noptions {{\n  {line}\n}}\n"));
        return Some(out);
    };
    let inner = &text[open + 1..close];
    let before_close = &text[open + 1..close];
    let line_start = text[..close].rfind('\n').map_or(0, |i| i + 1);
    let closing_prefix = &text[line_start..close];
    if closing_prefix.chars().all(|c| c == ' ' || c == '\t') {
        // The closing brace starts its line: add a line above it at the block's inner indent.
        let indent = format!("{closing_prefix}  ");
        let mut out = String::with_capacity(text.len() + indent.len() + line.len() + 2);
        out.push_str(&text[..line_start]);
        out.push_str(&indent);
        out.push_str(line);
        out.push('\n');
        out.push_str(&text[line_start..]);
        return Some(out);
    }
    if inner.trim().is_empty() {
        let mut out = String::with_capacity(text.len() + line.len() + 2);
        out.push_str(&text[..open + 1]);
        out.push(' ');
        out.push_str(line);
        out.push(' ');
        out.push_str(&text[close..]);
        return Some(out);
    }
    // Content and the closing brace share a line: add the property before the brace with the separator the line needs.
    let trimmed = before_close.trim_end_matches([' ', '\t']);
    let insert_at = open + 1 + trimmed.len();
    let separator = if trimmed.ends_with(';') { " " } else { "; " };
    let mut out = String::with_capacity(text.len() + separator.len() + line.len());
    out.push_str(&text[..insert_at]);
    out.push_str(separator);
    out.push_str(line);
    out.push_str(&text[insert_at..]);
    Some(out)
}

/// The notice when `scaffold.pkl`'s text leaves `releaseAutomerge` unset, or `None` when it sets the option.
pub fn notice_if_unset(text: &str) -> Option<&'static str> {
    (!sets_release_automerge(text)).then_some(NOTICE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "amends \"pkl/Config.pkl\"\n\noptions {\n  ecosystem = \"rust\"\n  toolchain = \"1.96.1\"\n}\n";

    #[test]
    fn an_options_block_without_the_option_is_unset_and_gains_the_line_at_its_indent() {
        assert!(!sets_release_automerge(HEAD));
        assert_eq!(notice_if_unset(HEAD), Some(NOTICE));
        let added = pinned(HEAD).expect("the line is added");
        assert_eq!(
            added,
            "amends \"pkl/Config.pkl\"\n\noptions {\n  ecosystem = \"rust\"\n  toolchain = \"1.96.1\"\n  releaseAutomerge = \"variable\"\n}\n"
        );
        assert!(sets_release_automerge(&added));
        assert_eq!(pinned(&added), None);
    }

    #[test]
    fn masked_blanks_comments_and_strings_and_keeps_every_other_byte_and_newline() {
        let cases = [
            ("", ""),
            ("abc", "abc"),
            ("a//x", "a   "),
            ("a//x\nb", "a   \nb"),
            ("a//x\r\nb", "a   \r\nb"),
            ("a//\"x\"\nb", "a     \nb"),
            ("a/", "a/"),
            ("a/*xy*/b", "a      b"),
            ("a/**/b", "a    b"),
            ("a/*//x*/b", "a       b"),
            ("a/*x\ny*/b", "a   \n   b"),
            ("a/*x/", "a    "),
            ("a/*x*", "a    "),
            ("a/*x/*y*/z*/b", "a           b"),
            ("a/*xy", "a    "),
            ("a\"xy\"b", "a    b"),
            ("a\"\"b", "a  b"),
            ("a\"//\"b", "a    b"),
            ("a\"x\ny\"b", "a  \n  b"),
            ("a\"xy", "a   "),
            ("a\"x\\", "a   "),
            ("a\"x\\\"y\\\\\"b", "a        b"),
            ("a#\"xy\"#b", "a      b"),
            ("a#\"xy\"#", "a      "),
            ("a#\"\"#", "a    "),
            ("a##\"x\"#y\"##b", "a          b"),
            ("a#\"x\"##b", "a     #b"),
            ("a#\"xy", "a    "),
            ("a##\"x\"", "a     "),
            ("a#b", "a#b"),
            ("a##b", "a##b"),
            ("a#", "a#"),
        ];
        for (input, expected) in cases {
            assert_eq!(masked(input), expected, "input {input:?}");
        }
    }

    #[test]
    fn a_comment_or_string_that_names_the_option_does_not_count_as_setting_it() {
        let text = format!(
            "{HEAD}// releaseAutomerge = \"always\"\nfiles {{ [\"a.txt\"] = new {{ content = \"releaseAutomerge = \\\"always\\\"\" }} }}\n/* releaseAutomerge = \"always\" */\n"
        );
        assert!(!sets_release_automerge(&text));
        assert!(pinned(&text).is_some());
    }

    #[test]
    fn the_option_is_found_inside_a_multiline_string_or_raw_string_only_when_it_is_code() {
        let raw = format!("{HEAD}notes = #\"releaseAutomerge = \\\"always\\\"\"#\n");
        assert!(!sets_release_automerge(&raw));
        let code = format!("{HEAD}  releaseAutomerge = \"always\"\n");
        assert!(sets_release_automerge(&code));
    }

    #[test]
    fn an_explicit_value_is_left_alone() {
        for value in [OLD, "always"] {
            let text = format!("{HEAD}  releaseAutomerge = \"{value}\"\n");
            assert!(sets_release_automerge(&text), "{value}");
            assert_eq!(pinned(&text), None, "{value}");
            assert_eq!(notice_if_unset(&text), None, "{value}");
        }
    }

    #[test]
    fn only_an_assignment_named_exactly_release_automerge_counts() {
        assert!(sets_release_automerge("releaseAutomerge = \"always\""));
        assert!(!sets_release_automerge("releaseAutomerge == \"always\""));
        assert!(!sets_release_automerge("my_releaseAutomerge = \"always\""));
        assert!(!sets_release_automerge(
            "releaseAutomergeCron = \"17 2 * * 1\""
        ));
    }

    #[test]
    fn a_single_line_options_block_gains_the_property_before_the_closing_brace() {
        let text = "amends \"x\"\noptions { ecosystem = \"rust\"; toolchain = \"1.96.1\" }\n";
        let out = pinned(text).expect("added");
        assert_eq!(
            out,
            "amends \"x\"\noptions { ecosystem = \"rust\"; toolchain = \"1.96.1\"; releaseAutomerge = \"variable\" }\n"
        );
        assert!(sets_release_automerge(&out));
    }

    #[test]
    fn an_empty_options_block_gains_the_property() {
        let out = pinned("amends \"x\"\noptions {}\n").expect("added");
        assert_eq!(
            out,
            "amends \"x\"\noptions { releaseAutomerge = \"variable\" }\n"
        );
    }

    #[test]
    fn a_config_with_no_options_block_gains_one_at_the_end() {
        let text = "amends \"x\"\nfiles { [\"a.txt\"] = new { content = \"x\\n\" } }\n";
        let out = pinned(text).expect("added");
        assert_eq!(
            out,
            "amends \"x\"\nfiles { [\"a.txt\"] = new { content = \"x\\n\" } }\n\noptions {\n  releaseAutomerge = \"variable\"\n}\n"
        );
        assert!(sets_release_automerge(&out));
    }

    #[test]
    fn a_config_without_a_final_newline_still_gets_one_before_the_options_block() {
        let out = pinned("amends \"x\"").expect("added");
        assert_eq!(
            out,
            "amends \"x\"\n\noptions {\n  releaseAutomerge = \"variable\"\n}\n"
        );
    }

    #[test]
    fn an_options_block_whose_brace_is_on_the_next_line_is_found() {
        let text = "amends \"x\"\noptions\n  {\n  ecosystem = \"rust\"\n}\n";
        let out = pinned(text).expect("added");
        assert_eq!(
            out,
            "amends \"x\"\noptions\n  {\n  ecosystem = \"rust\"\n  releaseAutomerge = \"variable\"\n}\n"
        );
    }

    #[test]
    fn an_options_declaration_with_no_block_before_another_block_appends_a_new_block() {
        let texts = [
            "amends \"x\"\noptions\nfiles { [\"a\"] = new { content = \"x\" } }\n",
            "amends \"x\"\noptions;\nfiles { [\"a\"] = new { content = \"x\" } }\n",
            "amends \"x\"\noptions }\nfiles { [\"a\"] = new { content = \"x\" } }\n",
            "amends \"x\"\noptions; files { [\"a\"] = new { content = \"x\" } }\n",
            "amends \"x\"\noptions } files { [\"a\"] = new { content = \"x\" } }\n",
            "options",
            "options\n",
        ];
        for text in texts {
            let out = pinned(text).expect("added");
            assert!(
                out.ends_with("\n\noptions {\n  releaseAutomerge = \"variable\"\n}\n"),
                "input {text:?}: {out:?}"
            );
            assert_eq!(
                out.matches("options {").count(),
                1,
                "input {text:?}: {out:?}"
            );
        }
    }

    #[test]
    fn an_indented_closing_brace_places_the_new_line_at_the_block_indent() {
        let out = pinned("amends \"x\"\noptions {\n  ecosystem = \"rust\"\n  }\n").expect("added");
        assert_eq!(
            out,
            "amends \"x\"\noptions {\n  ecosystem = \"rust\"\n    releaseAutomerge = \"variable\"\n  }\n"
        );
        let out = pinned("amends \"x\"\noptions {\n\tecosystem = \"rust\"\n\t}\n").expect("added");
        assert_eq!(
            out,
            "amends \"x\"\noptions {\n\tecosystem = \"rust\"\n\t  releaseAutomerge = \"variable\"\n\t}\n"
        );
    }

    #[test]
    fn a_nested_brace_inside_options_does_not_end_the_block() {
        let text = "amends \"x\"\noptions {\n  ecosystem = \"rust\"\n  without {\n    \"plumber\"\n  }\n  issueComponents {\n    \"ci\"\n  }\n}\n";
        let out = pinned(text).expect("added");
        assert_eq!(
            out,
            "amends \"x\"\noptions {\n  ecosystem = \"rust\"\n  without {\n    \"plumber\"\n  }\n  issueComponents {\n    \"ci\"\n  }\n  releaseAutomerge = \"variable\"\n}\n"
        );
    }

    #[test]
    fn a_block_whose_close_shares_a_line_with_a_property_gains_a_semicolon_separated_property() {
        let out = pinned("amends \"x\"\noptions {\n  ecosystem = \"rust\" }\n").expect("added");
        assert_eq!(
            out,
            "amends \"x\"\noptions {\n  ecosystem = \"rust\"; releaseAutomerge = \"variable\" }\n"
        );
        assert!(sets_release_automerge(&out));
    }
}
