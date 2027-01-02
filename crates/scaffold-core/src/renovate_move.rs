//! `migrate`'s move of a Renovate configuration that shadows the rendered one into a Preset.
//!
//! Renovate reads the first of its configuration files that exists, so a root `renovate.json5` is read instead of the
//! `.github/renovate.json5` the Renovate Builtin renders, and the Builtin refuses to render beside it. [`plan`] reads the
//! old file and writes a Preset that adds its rules to the rendered file, so that `migrate --write` can delete the old
//! file and the rules still apply.
//!
//! The file is JSON5, so it is not parsed into values: a small scanner cuts the top-level object into members, and each
//! member (and each package rule) is carried as the text it was written as, comments and all. The Preset places that text
//! in the Builtin's JSON with regular expressions and fails when the Builtin no longer has the shape it expects, so a
//! package change cannot make the move do nothing without a word.

use std::path::Path;

use crate::migrate::{MigrateError, PresetFile, raw_string};
use crate::pkl::renovate_config_in;

/// The file the Renovate Builtin renders, and where the old rules go.
pub const RENDERED: &str = ".github/renovate.json5";

/// The `$schema` the Builtin renders; an old file that names another one is told so.
const SCHEMA: &str = "https://docs.renovatebot.com/renovate-schema.json";

/// Top-level settings the Builtin renders itself, in a form the Preset can replace: the old file's value wins.
const REPLACED: [&str; 5] = [
    "semanticCommits",
    "schedule",
    "minimumReleaseAge",
    "prConcurrentLimit",
    "labels",
];

/// The Renovate configuration file under `root` that Renovate would read before [`RENDERED`], if there is one.
pub fn shadowing(root: &Path) -> Option<String> {
    let found = renovate_config_in(root);
    (!found.is_empty() && found != RENDERED).then_some(found)
}

/// The move of one old configuration file into a Preset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    /// The old file, relative to the root. `--write` deletes it.
    pub source: String,
    /// The Preset that carries its rules.
    pub preset: PresetFile,
    /// What the Preset carries over, one line each.
    pub carried: Vec<String>,
    /// What it leaves out, one line each, with the reason.
    pub left_out: Vec<String>,
    snippets: Vec<String>,
}

impl Move {
    /// Checks that the rendered `.github/renovate.json5`, with the Preset applied, holds every rule and setting of the old file as
    /// it was written.
    ///
    /// # Errors
    /// Names the first piece of the old file that is missing from `rendered`.
    pub fn verify(&self, rendered: &str) -> Result<(), MigrateError> {
        match self
            .snippets
            .iter()
            .find(|s| !rendered.contains(s.as_str()))
        {
            None => Ok(()),
            Some(missing) => Err(MigrateError::MissingPart {
                preset: self.preset.path.clone(),
                old: self.source.clone(),
                missing: missing.clone(),
            }),
        }
    }
}

/// A piece of the old file: its text, and the column where it started, to take the indentation off its later lines.
#[derive(Debug, Clone)]
struct Piece {
    text: String,
    col: usize,
}

#[derive(Debug)]
struct Member {
    leading: Vec<Piece>,
    key: String,
    key_text: String,
    value: Piece,
}

#[derive(Debug)]
struct Parsed {
    header: Vec<Piece>,
    members: Vec<Member>,
    tail: Vec<Piece>,
}

struct Scanner<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Scanner<'a> {
    fn new(text: &'a str) -> Self {
        Self { text, at: 0 }
    }

    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn advance(&mut self) {
        if let Some(c) = self.peek() {
            self.at += c.len_utf8();
        }
    }

    fn column(&self, at: usize) -> usize {
        let line_start = self.text[..at].rfind('\n').map_or(0, |i| i + 1);
        self.text[line_start..at].chars().count()
    }

    fn fail(&self, what: &str) -> MigrateError {
        let before = &self.text[..self.at];
        let line = before.matches('\n').count() + 1;
        MigrateError::Json5 {
            line,
            what: what.to_owned(),
        }
    }

    /// Skips one comment at the cursor and returns it.
    fn comment(&mut self) -> Result<Piece, MigrateError> {
        let start = self.at;
        let col = self.column(start);
        if self.rest().starts_with("//") {
            let end = self.rest().find('\n').unwrap_or(self.rest().len());
            self.at += end;
        } else {
            let Some(end) = self.rest()[2..].find("*/") else {
                return Err(self.fail("a comment is not closed"));
            };
            self.at += end + 4;
        }
        Ok(Piece {
            text: self.text[start..self.at].trim_end().to_owned(),
            col,
        })
    }

    fn at_comment(&self) -> bool {
        self.rest().starts_with("//") || self.rest().starts_with("/*")
    }

    /// Skips whitespace and comments, and returns the comments.
    fn trivia(&mut self) -> Result<Vec<Piece>, MigrateError> {
        let mut comments = Vec::new();
        loop {
            while self.peek().is_some_and(char::is_whitespace) {
                self.advance();
            }
            if self.at_comment() {
                comments.push(self.comment()?);
            } else {
                return Ok(comments);
            }
        }
    }

    /// Skips a quoted string at the cursor.
    fn string(&mut self) -> Result<(), MigrateError> {
        let Some(quote) = self.peek() else {
            return Err(self.fail("a string was expected"));
        };
        self.advance();
        loop {
            match self.peek() {
                None => return Err(self.fail("a string is not closed")),
                Some('\\') => {
                    self.advance();
                    self.advance();
                }
                Some(c) => {
                    self.advance();
                    if c == quote {
                        return Ok(());
                    }
                }
            }
        }
    }

    /// The text of one value, up to the `,` or the closing bracket that ends it. `col` is the column its lines are indented from.
    fn value(&mut self, col: usize) -> Result<Piece, MigrateError> {
        let start = self.at;
        let mut end = start;
        let mut depth = 0usize;
        loop {
            match self.peek() {
                None => return Err(self.fail("the file ends inside a value")),
                Some('"' | '\'') => {
                    self.string()?;
                    end = self.at;
                }
                Some('/') if self.at_comment() => {
                    self.comment()?;
                }
                Some('{' | '[') => {
                    depth += 1;
                    self.advance();
                    end = self.at;
                }
                Some('}' | ']') => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                    self.advance();
                    end = self.at;
                }
                Some(',') if depth == 0 => break,
                Some(c) => {
                    self.advance();
                    if !c.is_whitespace() {
                        end = self.at;
                    }
                }
            }
        }
        if end == start {
            return Err(self.fail("a value is missing"));
        }
        Ok(Piece {
            text: self.text[start..end].to_owned(),
            col,
        })
    }

    fn expect(&mut self, c: char) -> Result<(), MigrateError> {
        if self.peek() == Some(c) {
            self.advance();
            Ok(())
        } else {
            Err(self.fail(&format!("`{c}` was expected")))
        }
    }

    /// The key of a member: a quoted string or a bare name. Returns the key and the text as written.
    fn key(&mut self) -> Result<(String, String), MigrateError> {
        let start = self.at;
        if matches!(self.peek(), Some('"' | '\'')) {
            self.string()?;
            let written = self.text[start..self.at].to_owned();
            return Ok((written[1..written.len() - 1].to_owned(), written));
        }
        while self
            .peek()
            .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '$' || c == '-')
        {
            self.advance();
        }
        if self.at == start {
            return Err(self.fail("a key was expected"));
        }
        let written = self.text[start..self.at].to_owned();
        Ok((written.clone(), written))
    }

    /// The members of an object or the items of an array, after its opening bracket and up to its closing one, and the comments left
    /// after the last one. An item of an array has an empty key.
    fn members(&mut self, object: bool) -> Result<(Vec<Member>, Vec<Piece>), MigrateError> {
        let close = if object { '}' } else { ']' };
        let mut members = Vec::new();
        let mut carry: Vec<Piece> = Vec::new();
        loop {
            let mut leading = std::mem::take(&mut carry);
            leading.extend(self.trivia()?);
            if self.peek() == Some(close) {
                self.advance();
                return Ok((members, leading));
            }
            let col = self.column(self.at);
            let (key, key_text) = if object {
                let pair = self.key()?;
                leading.extend(self.trivia()?);
                self.expect(':')?;
                leading.extend(self.trivia()?);
                pair
            } else {
                (String::new(), String::new())
            };
            let value = self.value(col)?;
            members.push(Member {
                leading,
                key,
                key_text,
                value,
            });
            // Comments between a value and its comma belong to the next member.
            carry = self.trivia()?;
            match self.peek() {
                Some(',') => self.advance(),
                Some(c) if c == close => {}
                _ => return Err(self.fail("`,` or the end of the list was expected")),
            }
        }
    }
}

fn parse(text: &str) -> Result<Parsed, MigrateError> {
    let mut scanner = Scanner::new(text);
    let header = scanner.trivia()?;
    scanner.expect('{')?;
    let (members, mut tail) = scanner.members(true)?;
    tail.extend(scanner.trivia()?);
    if scanner.peek().is_some() {
        return Err(scanner.fail("there is text after the closing `}`"));
    }
    Ok(Parsed {
        header,
        members,
        tail,
    })
}

/// The items of an array value, or `None` when the value is not an array.
fn items(value: &Piece) -> Result<Option<Vec<Member>>, MigrateError> {
    if !value.text.starts_with('[') {
        return Ok(None);
    }
    let mut scanner = Scanner::new(&value.text);
    scanner.expect('[')?;
    Ok(Some(scanner.members(false)?.0))
}

/// `piece` at `indent` spaces: the indentation it had is taken off its later lines, and the new one put on.
fn indented(piece: &Piece, indent: usize) -> String {
    let pad = " ".repeat(indent);
    let block = piece.text.starts_with("/*");
    piece
        .text
        .lines()
        .enumerate()
        .map(|(n, line)| {
            if n == 0 {
                return format!("{pad}{line}");
            }
            let skip = line
                .chars()
                .take(piece.col)
                .take_while(|c| c.is_whitespace())
                .count();
            let body = &line[skip..];
            let extra = if block && body.starts_with('*') {
                " "
            } else {
                ""
            };
            format!("{pad}{extra}{body}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn unquoted(text: &str) -> &str {
    text.trim_matches(|c| c == '"' || c == '\'')
}

/// The text of one member or item: its comments, then `key: value`, at `indent` spaces.
fn member_text(member: &Member, indent: usize) -> String {
    let mut out: Vec<String> = member.leading.iter().map(|c| indented(c, indent)).collect();
    let value = indented(&member.value, indent);
    let value = value.trim_start();
    out.push(if member.key_text.is_empty() {
        format!("{}{value}", " ".repeat(indent))
    } else {
        format!("{}{}: {value}", " ".repeat(indent), member.key_text)
    });
    out.join("\n")
}

/// One edit of the rendered file: where it applies, and the text that goes there.
struct Step {
    pattern: String,
    text: String,
    last: bool,
}

fn pkl_comment(lines: impl IntoIterator<Item = String>) -> String {
    lines
        .into_iter()
        .flat_map(|l| l.lines().map(str::to_owned).collect::<Vec<_>>())
        .map(|l| format!("//   {}\n", l.trim_end()))
        .collect()
}

#[derive(Default)]
struct Collected {
    carried: Vec<String>,
    left_out: Vec<String>,
    snippets: Vec<String>,
    steps: Vec<Step>,
    rules: Vec<String>,
    extends: Vec<String>,
}

impl Collected {
    fn member(&mut self, source: &str, member: &Member) -> Result<(), MigrateError> {
        match member.key.as_str() {
            "$schema" => {
                if unquoted(&member.value.text) != SCHEMA {
                    self.left_out.push(format!(
                        "$schema {}: the rendered file names {SCHEMA}",
                        member.value.text
                    ));
                }
            }
            "extends" => match items(&member.value).map_err(|e| e.within(source))? {
                None => self.left_out.push(format!(
                    "extends {}: it is not a list, so it could not be added to the rendered one",
                    member.value.text
                )),
                Some(list) => {
                    for item in list
                        .iter()
                        .filter(|i| unquoted(&i.value.text) != "config:recommended")
                    {
                        self.extends.push(member_text(item, 4));
                        self.snippets.push(member_text(item, 4));
                        self.carried.push(format!("extends {}", item.value.text));
                    }
                }
            },
            "packageRules" => match items(&member.value).map_err(|e| e.within(source))? {
                None => self.left_out.push(
                    "packageRules: it is not a list, so its rules could not be added".to_owned(),
                ),
                Some(list) => {
                    for rule in &list {
                        self.rules.push(member_text(rule, 4));
                        self.snippets.push(member_text(rule, 4));
                    }
                    self.carried.push(format!("{} package rule(s)", list.len()));
                }
            },
            key if REPLACED.contains(&key) => {
                let at = member_text(member, 2);
                self.steps.push(Step {
                    pattern: format!("(?s)\\n  \"{key}\": .*?,\\n(?=  \")"),
                    text: format!("\n{at},\n"),
                    last: false,
                });
                self.snippets.push(at);
                self.carried
                    .push(format!("{key}, replacing the one the Builtin renders"));
            }
            key => {
                let at = member_text(member, 2);
                self.steps.push(Step {
                    pattern: "\\n  \"packageRules\": \\[".to_owned(),
                    text: format!("\n{at},\n  \"packageRules\": ["),
                    last: false,
                });
                self.snippets.push(at);
                self.carried.push(key.to_owned());
            }
        }
        Ok(())
    }

    fn finish(&mut self, parsed: &Parsed) {
        if !self.extends.is_empty() {
            self.steps.push(Step {
                pattern: "\"config:recommended\"".to_owned(),
                text: format!("\"config:recommended\",\n{}", self.extends.join(",\n")),
                last: false,
            });
        }
        if !self.rules.is_empty() {
            self.steps.push(Step {
                pattern: "\\n    \\}\\n  \\]\\n\\}\\n$".to_owned(),
                text: format!("\n    }},\n{}\n  ]\n}}\n", self.rules.join(",\n")),
                last: true,
            });
        }
        if !parsed.tail.is_empty() {
            self.left_out.push(format!(
                "comments after the last setting: {}",
                parsed
                    .tail
                    .iter()
                    .map(|c| c.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
        }
    }
}

/// Writes the Preset that moves `source`, an old Renovate configuration under `root`, into the rendered file. `path` is where the
/// Preset goes (under `presets/`); the two imports are the addresses of the package's `GenFiles.pkl` and `Presets.pkl`.
///
/// # Errors
/// The file cannot be read, is not UTF-8 text, or is not JSON5.
pub fn plan(
    root: &Path,
    source: &str,
    path: &str,
    genfile_import: &str,
    presets_import: &str,
) -> Result<Move, MigrateError> {
    let bytes = std::fs::read(root.join(source)).map_err(|e| MigrateError::Unreadable {
        path: source.to_owned(),
        source: e,
    })?;
    let text = String::from_utf8(bytes).map_err(|_| MigrateError::NotText {
        path: source.to_owned(),
    })?;
    let parsed = parse(&text).map_err(|e| e.within(source))?;
    let mut collected = Collected::default();
    for member in &parsed.members {
        collected.member(source, member)?;
    }
    collected.finish(&parsed);
    let preset = PresetFile {
        text: preset_text(
            source,
            genfile_import,
            presets_import,
            &parsed,
            &collected.carried,
            &collected.left_out,
            &collected.steps,
        ),
        path: path.to_owned(),
        target: RENDERED.to_owned(),
        // The move reports its own `carried:` lines; the `adds` lines are for a file kept whole.
        adds: Vec::new(),
    };
    Ok(Move {
        source: source.to_owned(),
        preset,
        carried: collected.carried,
        left_out: collected.left_out,
        snippets: collected.snippets,
    })
}

fn preset_text(
    source: &str,
    genfile_import: &str,
    presets_import: &str,
    parsed: &Parsed,
    carried: &[String],
    left_out: &[String],
    steps: &[Step],
) -> String {
    let mut out = format!(
        "// Written by `pantheon-scaffold migrate` from {source}. Renovate reads that file before {RENDERED}, the one the scaffold renders,\n// so its rules would never apply beside the Builtin. This Preset adds them to the rendered file, and migrate --write deletes {source}.\n// It follows the Builtin when the package changes, and fails, naming the part, when the rendered file no longer has the shape it edits.\n"
    );
    if !carried.is_empty() {
        out.push_str("// Carried over, as written, comments included:\n");
        out.push_str(&pkl_comment(carried.iter().cloned()));
    }
    if !left_out.is_empty() {
        out.push_str("// Left out:\n");
        out.push_str(&pkl_comment(left_out.iter().cloned()));
    }
    if !parsed.header.is_empty() {
        out.push_str("// The comments at the top of the old file:\n");
        out.push_str(&pkl_comment(parsed.header.iter().map(|c| c.text.clone())));
    }
    out.push_str(&format!(
        "import \"{genfile_import}\"\nimport \"{presets_import}\"\n\n"
    ));
    out.push_str(
        "// Cut and join at the match: replaceFirstMapped and replaceLastMapped double the backslashes of what the mapper returns.\nlocal function edit(text: String, pattern: Regex, with: String, last: Boolean): String =\n  let (found = pattern.findMatchesIn(text))\n    if (found.isEmpty)\n      throw(\"preset: the rendered .github/renovate.json5 has nothing that matches \\(pattern.pattern), so the Builtin changed shape and this Preset has to be revisited\")\n    else\n      let (m = if (last) found.last else found.first)\n        text.substring(0, m.start) + with + text.substring(m.end, text.length)\n\n",
    );
    out.push_str(&format!(
        "function apply(files: Mapping<String, GenFiles.GenFile>): Mapping<String, GenFiles.GenFile> =\n  Presets.amendFile(files, \"{RENDERED}\", (f) -> (f) {{\n    content =\n"
    ));
    let mut previous = "f.content".to_owned();
    for (n, step) in steps.iter().enumerate() {
        let name = format!("c{}", n + 1);
        out.push_str(&format!(
            "      let ({name} = edit({previous}, Regex({}), {}, {}))\n",
            raw_string_inline(&step.pattern),
            raw_string(&step.text),
            step.last
        ));
        previous = name;
    }
    out.push_str(&format!("      {previous}\n  }})\n"));
    out
}

/// A single-line pkl raw string.
fn raw_string_inline(text: &str) -> String {
    let longest = text
        .split(|c| c != '#')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let hashes = "#".repeat(longest + 1);
    format!("{hashes}\"{text}\"{hashes}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::put;

    const PERSONALITIES: &str = r#"// Renovate configuration — automated dependency updates.
// Reference: https://docs.renovatebot.com/configuration-options/
{
  $schema: 'https://docs.renovatebot.com/renovate-schema.json',
  extends: ['config:recommended'],

  // Weekly cadence: only open/update branches in a 4h window on Monday
  // mornings, UK time.
  timezone: 'Europe/London',
  schedule: ['* 6-9 * * 1'],

  packageRules: [
    {
      description:
        'Group every minor/patch update into one weekly PR. Excludes 0.x versions.',
      matchUpdateTypes: ['minor', 'patch'],
      matchCurrentVersion: '!/^0\\./',
      groupName: 'non-major dependencies',
      automerge: true,
      // The repo already has "Allow auto-merge" enabled.
      platformAutomerge: true,
    },
    {
      description: 'Major updates stay as their own PR.',
      matchUpdateTypes: ['major'],
      automerge: false,
      reviewers: ['thoroc'],
    },
  ],
}
"#;

    fn planned(text: &str) -> Move {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "renovate.json5", text);
        plan(
            dir.path(),
            "renovate.json5",
            "presets/renovate.pkl",
            "package://x/GenFiles.pkl",
            "package://x/Presets.pkl",
        )
        .unwrap()
    }

    #[test]
    fn a_root_file_shadows_the_rendered_one_and_the_rendered_one_does_not() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(shadowing(dir.path()), None);
        put(dir.path(), ".github/renovate.json5", "{}");
        assert_eq!(shadowing(dir.path()), None);
        put(dir.path(), "renovate.json5", "{}");
        assert_eq!(shadowing(dir.path()).as_deref(), Some("renovate.json5"));
    }

    #[test]
    fn the_members_of_the_file_are_cut_with_their_comments() {
        let parsed = parse(PERSONALITIES).unwrap();
        let keys: Vec<&str> = parsed.members.iter().map(|m| m.key.as_str()).collect();
        assert_eq!(
            keys,
            ["$schema", "extends", "timezone", "schedule", "packageRules"]
        );
        assert_eq!(parsed.header.len(), 2);
        let timezone = &parsed.members[2];
        assert_eq!(timezone.leading.len(), 2);
        assert_eq!(timezone.value.text, "'Europe/London'");
        let rules = items(&parsed.members[4].value).unwrap().unwrap();
        assert_eq!(rules.len(), 2);
        assert!(rules[0].value.text.contains("platformAutomerge: true"));
    }

    #[test]
    fn a_string_holding_brackets_commas_and_comment_markers_does_not_end_a_value() {
        let parsed = parse("{ a: 'x, }] // not a comment', b: \"/* nor this */\" }").unwrap();
        assert_eq!(parsed.members[0].value.text, "'x, }] // not a comment'");
        assert_eq!(parsed.members[1].value.text, "\"/* nor this */\"");
    }

    #[test]
    fn a_file_that_is_not_json5_is_refused_with_its_line() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "renovate.json5", "{\n  a: [1, 2\n");
        let err = plan(dir.path(), "renovate.json5", "p.pkl", "g", "p").unwrap_err();
        assert!(err.to_string().contains("renovate.json5"), "{err}");
        assert!(err.to_string().contains("line"), "{err}");
    }

    #[test]
    fn the_rules_and_settings_are_carried_as_they_were_written() {
        let moved = planned(PERSONALITIES);
        assert_eq!(
            moved.carried,
            [
                "timezone",
                "schedule, replacing the one the Builtin renders",
                "2 package rule(s)"
            ]
        );
        assert!(moved.left_out.is_empty(), "{:?}", moved.left_out);
        let text = &moved.preset.text;
        assert!(text.contains("      automerge: true,\n      // The repo already has \"Allow auto-merge\" enabled.\n      platformAutomerge: true,\n"));
        assert!(text.contains("  // Weekly cadence: only open/update branches in a 4h window on Monday\n  // mornings, UK time.\n  timezone: 'Europe/London',"));
    }

    #[test]
    fn a_different_schema_and_extra_extends_entries_are_named() {
        let moved = planned(
            "{ $schema: 'https://example.com/x.json', extends: ['config:recommended', ':dependencyDashboard'], }",
        );
        assert_eq!(moved.carried, ["extends ':dependencyDashboard'"]);
        assert_eq!(moved.left_out.len(), 1);
        assert!(
            moved.left_out[0].starts_with("$schema"),
            "{:?}",
            moved.left_out
        );
    }

    #[test]
    fn verify_names_a_part_that_did_not_reach_the_rendered_file() {
        let moved = planned(PERSONALITIES);
        let err = moved.verify("{}").unwrap_err();
        assert!(err.to_string().contains("timezone"), "{err}");
        let all = moved.snippets.join("\n");
        assert!(moved.verify(&all).is_ok());
    }

    #[test]
    fn an_error_names_the_line_it_is_on() {
        let err = parse("{\n  a: 1,\n  b: ]\n}").unwrap_err();
        assert!(err.to_string().contains("at line 3"), "{err}");
    }

    #[test]
    fn a_block_comment_is_kept_whole_and_the_text_after_it_still_parses() {
        let parsed = parse("/* top */\n{ /* one */ a: 1, /* two\n */ b: 2 }").unwrap();
        assert_eq!(parsed.header[0].text, "/* top */");
        assert_eq!(parsed.members[0].leading[0].text, "/* one */");
        assert_eq!(parsed.members[1].leading[0].text, "/* two\n */");
        assert_eq!(parsed.members[1].value.text, "2");
        assert!(parse("{ /* open a: 1 }").is_err());
    }

    #[test]
    fn a_comment_inside_a_value_is_not_part_of_it_and_a_lone_slash_is() {
        let parsed = parse("{ a: 1 // note\n, b: 4/2 }").unwrap();
        assert_eq!(parsed.members[0].value.text, "1");
        assert_eq!(parsed.members[1].value.text, "4/2");
    }

    #[test]
    fn a_quoted_key_loses_only_its_quotes() {
        let parsed = parse("{ \"a-b\": 1, 'c': 2 }").unwrap();
        assert_eq!(parsed.members[0].key, "a-b");
        assert_eq!(parsed.members[0].key_text, "\"a-b\"");
        assert_eq!(parsed.members[1].key, "c");
    }

    #[test]
    fn a_closing_bracket_of_the_wrong_kind_is_refused() {
        let err = parse("{ a: 1 ]").unwrap_err();
        assert!(
            err.to_string().contains("`,` or the end of the list"),
            "{err}"
        );
    }

    #[test]
    fn a_block_comment_keeps_its_stars_aligned_and_other_text_is_not_nudged() {
        let comment = Piece {
            text: "/* a\n * b\n   c */".to_owned(),
            col: 2,
        };
        assert_eq!(indented(&comment, 4), "    /* a\n     * b\n     c */");
        let value = Piece {
            text: "a\n*y".to_owned(),
            col: 0,
        };
        assert_eq!(indented(&value, 2), "  a\n  *y");
    }

    #[test]
    fn the_preset_names_what_it_carries_leaves_out_and_keeps_from_the_header() {
        let moved = planned(
            "// Top note.\n{ $schema: 'https://example.com/x.json', extends: ['config:recommended', ':dependencyDashboard'],\n  timezone: 'Europe/London', // trailing\n}",
        );
        let text = &moved.preset.text;
        assert!(text.contains("// Carried over, as written, comments included:\n//   extends ':dependencyDashboard'\n//   timezone\n"), "{text}");
        assert!(
            text.contains("// Left out:\n//   $schema 'https://example.com/x.json'"),
            "{text}"
        );
        assert!(
            text.contains("// The comments at the top of the old file:\n//   // Top note.\n"),
            "{text}"
        );
        assert!(
            text.contains("\"config:recommended\",\n    ':dependencyDashboard'"),
            "{text}"
        );
        assert!(
            moved
                .left_out
                .iter()
                .any(|l| l.contains("comments after the last setting: // trailing")),
            "{:?}",
            moved.left_out
        );
    }

    #[test]
    fn a_file_with_nothing_to_carry_writes_a_preset_with_no_edit_and_no_lists() {
        let moved = planned("{ extends: ['config:recommended'] }");
        let text = &moved.preset.text;
        for absent in ["Carried over", "Left out", "comments at the top", "Regex("] {
            assert!(!text.contains(absent), "{absent} in {text}");
        }
        assert!(moved.left_out.is_empty());
    }

    #[test]
    fn a_raw_string_has_more_hashes_than_any_run_in_the_text() {
        assert_eq!(raw_string_inline("a"), "#\"a\"#");
        assert_eq!(raw_string_inline("a##b#"), "###\"a##b#\"###");
    }
}
