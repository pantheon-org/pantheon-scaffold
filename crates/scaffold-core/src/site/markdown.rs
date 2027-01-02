//! The body of a page: its first heading, its links and its images. A Markdown parser finds them, so text inside code is never a link,
//! and only their own characters change in the copy.

use std::ops::Range;

use pulldown_cmark::{Event, HeadingLevel, LinkType, Options, Parser, Tag, TagEnd};
use regex::Regex;

use super::error::SiteError;
use super::links::{Kind, Target, is_elsewhere};

/// What the body of a page holds.
#[derive(Debug, Default)]
pub(super) struct Body {
    /// The text of the first level-one heading, when it has any.
    pub(super) heading: Option<String>,
    /// The body without that heading, with its links pointing where they lead on the site.
    pub(super) text: String,
    /// The files of the repository the page shows.
    pub(super) images: Vec<String>,
    /// Each with the number of its line in the body, from 1.
    pub(super) problems: Vec<(usize, String)>,
}

/// A link or an image whose text is still being read.
struct Open {
    kind: Kind,
    /// Where its text ends, as far as it is read.
    text_end: usize,
    destination: String,
    title: String,
    form: LinkType,
}

/// Replaces a piece of the text.
struct Edit {
    range: Range<usize>,
    text: String,
    image: Option<String>,
}

type Resolve<'a> = dyn Fn(&str, Kind) -> Result<Target, SiteError> + 'a;

struct Reader<'a> {
    source: &'a str,
    resolve: &'a Resolve<'a>,
    open: Vec<Open>,
    edits: Vec<Edit>,
    problems: Vec<(usize, String)>,
    /// How many elements are open around the current one.
    depth: usize,
    heading: Option<(Range<usize>, String)>,
    in_heading: bool,
}

/// Reads the body of a page and writes its copy.
pub(super) fn convert(source: &str, resolve: &Resolve<'_>) -> Body {
    let options = Options::from_iter([
        Options::ENABLE_TABLES,
        Options::ENABLE_FOOTNOTES,
        Options::ENABLE_STRIKETHROUGH,
    ]);
    let events = Parser::new_ext(source, options).into_offset_iter();
    // Every link that uses a definition is written out in full, so the definitions, which still hold the old paths, are left out.
    let definitions: Vec<Edit> = events
        .reference_definitions()
        .iter()
        .map(|(_, definition)| Edit {
            range: definition.span.clone(),
            text: String::new(),
            image: None,
        })
        .collect();
    let mut reader = Reader {
        source,
        resolve,
        open: Vec::new(),
        edits: definitions,
        problems: Vec::new(),
        depth: 0,
        heading: None,
        in_heading: false,
    };
    for (event, range) in events {
        reader.read(event, range);
    }
    reader.finish()
}

impl Reader<'_> {
    fn read(&mut self, event: Event<'_>, range: Range<usize>) {
        if let Some(open) = self.open.last_mut()
            && !matches!(event, Event::End(TagEnd::Link | TagEnd::Image))
        {
            open.text_end = open.text_end.max(range.end);
        }
        match event {
            Event::Start(tag) => {
                self.start(tag, range);
                self.depth += 1;
            }
            Event::End(tag) => {
                self.depth -= 1;
                match tag {
                    TagEnd::Link | TagEnd::Image => self.close(range.end),
                    TagEnd::Heading(HeadingLevel::H1) => self.in_heading = false,
                    _ => {}
                }
            }
            Event::Text(text) | Event::Code(text) => self.title_text(&text),
            Event::SoftBreak | Event::HardBreak => self.title_text(" "),
            Event::InlineHtml(_) => self.html(range),
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag<'_>, range: Range<usize>) {
        let (kind, form, destination, title) = match tag {
            Tag::Link {
                link_type,
                dest_url,
                title,
                ..
            } => (Kind::Link, link_type, dest_url, title),
            Tag::Image {
                link_type,
                dest_url,
                title,
                ..
            } => (Kind::Image, link_type, dest_url, title),
            Tag::HtmlBlock => return self.html(range),
            Tag::Heading {
                level: HeadingLevel::H1,
                ..
            } if self.depth == 0 && self.heading.is_none() => {
                self.heading = Some((range, String::new()));
                self.in_heading = true;
                return;
            }
            _ => return,
        };
        self.open.push(Open {
            kind,
            text_end: range.start,
            destination: destination.into_string(),
            title: title.into_string(),
            form,
        });
    }

    /// Adds to the page's title, which leaves out what an image in the heading says.
    fn title_text(&mut self, text: &str) {
        let in_image = self.open.iter().any(|open| open.kind == Kind::Image);
        if let Some((_, title)) = &mut self.heading
            && self.in_heading
            && !in_image
        {
            title.push_str(text);
        }
    }

    /// The end of a link or an image, at `end`.
    fn close(&mut self, end: usize) {
        let open = self
            .open
            .pop()
            .expect("the parser closes only what it opened");
        // The parser leaves the empty brackets of `[text][]` out of its range.
        let empty =
            matches!(open.form, LinkType::Collapsed) && self.source[end..].starts_with("[]");
        let end = if empty { end + 2 } else { end };
        if let Some(around) = self.open.last_mut() {
            around.text_end = around.text_end.max(end);
        }
        if matches!(open.form, LinkType::Autolink | LinkType::Email) {
            return;
        }
        let bracket = self.source[open.text_end..end]
            .find(']')
            .expect("the text of a link ends with a bracket");
        let range = open.text_end + bracket..end;
        let (destination, image) = match (self.resolve)(&open.destination, open.kind) {
            Ok(Target::Unchanged) if open.form == LinkType::Inline => return,
            Ok(Target::Unchanged) => (open.destination, None),
            Ok(Target::Address(address)) => (address, None),
            Ok(Target::Image { file, address }) => (address, Some(file)),
            Err(problem) => return self.problem(range.start, problem.to_string()),
        };
        let text = format!("]({}{})", written(&destination), title(&open.title));
        self.edits.push(Edit { range, text, image });
    }

    /// Raw HTML is copied as it is. A link in it that leads nowhere fails the build, but an image does not, so it is refused here.
    fn html(&mut self, range: Range<usize>) {
        for (at, image) in html_images(&self.source[range.clone()]) {
            self.problem(
                range.start + at,
                format!("the image {image} is in raw HTML, where its path is not changed for the site. Write it as ![text]({image}), or give its full address"),
            );
        }
    }

    fn problem(&mut self, at: usize, text: String) {
        let line = self.source[..at].matches('\n').count() + 1;
        self.problems.push((line, text));
    }

    fn finish(self) -> Body {
        let mut edits = self.edits;
        let heading = self.heading.and_then(|(range, title)| {
            let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
            (!title.is_empty()).then_some((range, title))
        });
        // The site prints the title, so the heading that gave it is taken out. One with no text gave none, and stays with what it holds.
        if let Some((range, _)) = &heading {
            let range = range.clone();
            edits.retain(|edit| !range.contains(&edit.range.start));
            edits.push(Edit {
                range,
                text: String::new(),
                image: None,
            });
        }
        edits.sort_by_key(|edit| edit.range.start);
        let mut body = Body {
            problems: self.problems,
            heading: heading.map(|(_, title)| title),
            ..Body::default()
        };
        let mut done = 0;
        for edit in edits {
            body.text.push_str(&self.source[done..edit.range.start]);
            body.text.push_str(&edit.text);
            body.images.extend(edit.image);
            done = edit.range.end;
        }
        body.text.push_str(&self.source[done..]);
        body.text = without_a_fence(body.text);
        body
    }
}

/// The text with a first line that cannot be taken for the start of front matter. Astro reads the text of a page once more after the
/// front matter is off, and drops everything from a first `---` or `+++` to the next one without a word.
fn without_a_fence(text: String) -> String {
    let start = text.len() - text.trim_start().len();
    let (blank, rest) = text.split_at(start);
    let at_line_start = blank.is_empty() || blank.ends_with('\n');
    if !at_line_start || !(rest.starts_with("---") || rest.starts_with("+++")) {
        return text;
    }
    let line = rest.lines().next().unwrap_or_default();
    if line.chars().all(|c| c == '-' || c.is_whitespace()) {
        format!("{blank}***{}", &rest[line.len()..])
    } else {
        format!("{blank}\\{rest}")
    }
}

/// A destination as Markdown reads it back unchanged between brackets.
fn written(destination: &str) -> String {
    destination
        .chars()
        .map(|c| match c {
            '&' => "&amp;".to_owned(),
            ' ' | '(' | ')' | '<' | '>' | '\\' | '|' => format!("%{:02X}", u32::from(c)),
            c => c.to_string(),
        })
        .collect()
}

/// The title of a link, with the space before it, or nothing.
fn title(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let mut out = String::from(" \"");
    for c in text.chars() {
        match c {
            '"' | '\\' | '|' | '&' => out.extend(['\\', c]),
            '\n' => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The images raw HTML takes from a path, with where each tag starts.
fn html_images(html: &str) -> Vec<(usize, String)> {
    let tag = Regex::new(r#"(?is)<!--.*?-->|<(?:img|source)\b((?:[^>"']|"[^"]*"|'[^']*')*)>"#)
        .expect("a valid pattern");
    let attribute =
        Regex::new(r#"(?is)(?:^|\s)(src|srcset)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))"#)
            .expect("a valid pattern");
    let mut found = Vec::new();
    for tag in tag.captures_iter(html) {
        // A comment is matched so that a tag inside it is passed over. It has no attributes.
        let Some(attributes) = tag.get(1) else {
            continue;
        };
        let start = tag.get(0).map_or(0, |whole| whole.start());
        for value in attribute.captures_iter(attributes.as_str()) {
            let text = value
                .iter()
                .skip(2)
                .flatten()
                .next()
                .map_or("", |v| v.as_str());
            let several = value[1].eq_ignore_ascii_case("srcset") && !text.contains("data:");
            let sources = if several {
                text.split(',').collect()
            } else {
                vec![text]
            };
            found.extend(
                sources
                    .iter()
                    .filter_map(|source| source.split_whitespace().next())
                    .filter(|source| !is_elsewhere(source))
                    .map(|source| (start, source.to_owned())),
            );
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in for the resolver: `same` stays, `none` is missing, and everything else is under `/x/`.
    fn body(source: &str) -> Body {
        convert(source, &|destination, kind| match (destination, kind) {
            (d, _) if d.starts_with("same") => Ok(Target::Unchanged),
            (d @ "none", _) => Err(SiteError::Missing {
                destination: d.to_owned(),
            }),
            (d, Kind::Link) => Ok(Target::Address(format!("/x/{d}"))),
            (d, Kind::Image) => Ok(Target::Image {
                file: d.to_owned(),
                address: format!("/i/{d}"),
            }),
        })
    }

    /// The links and images a text holds, in order, and its copy with each left as it is.
    fn links(text: &str) -> (Vec<(String, Kind)>, Body) {
        let seen = std::cell::RefCell::new(Vec::new());
        let copy = convert(text, &|link, kind| {
            seen.borrow_mut().push((written(link), kind));
            Ok(Target::Unchanged)
        });
        (seen.into_inner(), copy)
    }

    /// Any text at all is copied without a panic, and its copy has the same links. Left out of the second: a heading takes its links
    /// with it, and in a quote or a footnote the line after a definition can become part of something else once the definition is gone.
    #[test]
    fn a_copy_has_the_links_of_its_source() {
        const PIECES: [&str; 32] = [
            "[",
            "]",
            "(",
            ")",
            "![",
            "](",
            "][r]",
            "[]",
            "[r]: b\n",
            "[^1]: ",
            "[^1]",
            "#",
            " ",
            "\n",
            "\n\n",
            "`",
            "```\n",
            "*",
            "> ",
            "- ",
            "\\",
            "<",
            ">",
            "<img src=a>",
            "&amp;",
            "\"",
            "|",
            "|-|\n",
            "é",
            "a",
            "===\n",
            "~~",
        ];
        fn holds(picks: Vec<u8>) -> bool {
            let source: String = picks
                .iter()
                .map(|pick| PIECES[usize::from(*pick) % PIECES.len()])
                .collect();
            body(&source);
            let (before, copy) = links(&source);
            let in_footnote = source
                .split("[^1]: ")
                .skip(1)
                .any(|note| note.trim_start().starts_with("[r]: "));
            source.contains('>')
                || in_footnote
                || copy.heading.is_some()
                || links(&copy.text).0 == before
        }
        quickcheck::QuickCheck::new()
            .tests(1_000)
            .quickcheck(holds as fn(Vec<u8>) -> bool);
    }

    #[test]
    fn links_in_every_form_are_written_out() {
        for (source, copy) in [
            ("[a](b)", "[a](/x/b)"),
            ("[a](<b c>)", "[a](/x/b%20c)"),
            (
                "[a](b 'say \"hi\" | \\\\')",
                "[a](/x/b \"say \\\"hi\\\" \\| \\\\\")",
            ),
            ("[a](b \"one\ntwo\")", "[a](/x/b \"one two\")"),
            ("[](b)", "[](/x/b)"),
            ("[a](b)[]", "[a](/x/b)[]"),
            ("[`c]` *d*](b)", "[`c]` *d*](/x/b)"),
            ("[a [n] \\]](b)", "[a [n] \\]](/x/b)"),
            ("[a](b?c&amp;d)", "[a](/x/b?c&amp;d)"),
            ("[a](b\\(1\\))", "[a](/x/b%281%29)"),
            ("[![i](p.png)](b)", "[![i](/i/p.png)](/x/b)"),
            ("[a][r]\n\n[r]: b 'T'\n", "[a](/x/b \"T\")\n\n\n"),
            ("[r]: b\n\nText\n", "\n\nText\n"),
            ("[r][]\n\n[r]: b\n", "[r](/x/b)\n\n\n"),
            ("[![r][]](b)\n\n[r]: p\n", "[![r](/i/p)](/x/b)\n\n\n"),
            ("[r]\n\n[r]: same\n", "[r](same)\n\n\n"),
            ("![i][r] [l][r]\n\n[r]: p\n", "![i](/i/p) [l](/x/p)\n\n\n"),
            ("> [a\n> b](c)\n", "> [a\n> b](/x/c)\n"),
            (
                "| a |\n|---|\n| [b](c) |\n",
                "| a |\n|---|\n| [b](/x/c) |\n",
            ),
            ("x[^1]\n\n[^1]: [b](c)\n", "x[^1]\n\n[^1]: [b](/x/c)\n"),
        ] {
            assert_eq!(body(source).text, copy, "{source}");
        }
    }

    #[test]
    fn what_is_not_a_link_to_change_is_kept_to_the_letter() {
        for source in [
            "`[a](b)`",
            "```\n[a](b)\n# no\n```\n",
            "    [a](b)\n",
            "\\[a](b)",
            "[a](same  'x' )",
            "<https://e.example/> <a@e.example>",
            "[a] and [a][b]",
            "<a href=\"b\">c</a>",
            "a  \nb\\\n\n* c\n",
        ] {
            let found = body(source);
            assert_eq!(found.text, source);
            assert!(
                found.problems.is_empty() && found.heading.is_none() && found.images.is_empty()
            );
        }
    }

    /// It gives the page no title, so nothing else would show what it holds.
    #[test]
    fn a_first_heading_with_no_text_stays() {
        for (source, copy) in [
            ("[][r]\n===\n[r]: b\n", "[](/x/b)\n===\n\n"),
            (
                "# ![logo](a.png)\n\nText\n",
                "# ![logo](/i/a.png)\n\nText\n",
            ),
        ] {
            let found = body(source);
            assert_eq!(found.heading, None, "{source}");
            assert_eq!(found.text, copy, "{source}");
        }
        assert_eq!(body("# ![logo](a.png)\n").images, ["a.png"]);
    }

    #[test]
    fn the_first_level_one_heading_is_taken_out() {
        for (source, heading, copy) in [
            ("# A `b` *c*\n\nText\n", "A b c", "\nText\n"),
            ("A\nb\n===\nText\n", "A b", "Text\n"),
            ("x\n\n# A #\n\n# B\n", "A", "x\n\n\n# B\n"),
            ("## a\n\n# [B](c) ![i](p)\n", "B", "## a\n\n"),
            ("> # q\n\n# A", "A", "> # q\n\n"),
        ] {
            let found = body(source);
            assert_eq!(found.heading.as_deref(), Some(heading), "{source}");
            assert_eq!(found.text, copy, "{source}");
            assert!(found.images.is_empty(), "{source}");
        }
        assert_eq!(body("#\n\nText\n").heading, None);
    }

    /// Astro reads a page's text once more, and takes a first line like these for the start of front matter.
    #[test]
    fn the_copy_never_starts_like_front_matter() {
        for (source, copy) in [
            ("# A\n\n---\n\n## B\n\n---\n", "\n***\n\n## B\n\n---\n"),
            ("---\nText\n", "***\nText\n"),
            ("\n----- -\n", "\n***\n"),
            ("---", "***"),
            ("--- a\n", "\\--- a\n"),
            ("+++\na\n", "\\+++\na\n"),
            (" ---\n", " ---\n"),
            ("--\n", "--\n"),
            ("a\n\n---\n", "a\n\n---\n"),
        ] {
            assert_eq!(body(source).text, copy, "{source}");
        }
    }

    #[test]
    fn the_images_of_the_page_are_listed() {
        assert_eq!(body("![a](p) ![b](same)\n\n![c](q)").images, ["p", "q"]);
    }

    #[test]
    fn each_problem_has_its_line() {
        let found = body("# A [x](none)\n\n![y](none) z\n<p>\n<img src=q>\n");
        let lines: Vec<usize> = found.problems.iter().map(|(line, _)| *line).collect();
        assert_eq!(lines, [1, 3, 5]);
        let inline = body("a\nb <img src=q> c\n");
        assert_eq!(inline.problems.len(), 1);
        assert_eq!(inline.problems[0].0, 2);
        let block = body("a\n\n<p>\n<img\n src='q'>\n</p>\n");
        assert_eq!(block.problems.len(), 1);
        assert_eq!(block.problems[0].0, 4);
        assert!(block.problems[0].1.contains("![text](q)"));
    }

    #[test]
    fn images_in_raw_html_are_found() {
        for (html, images) in [
            ("<img src=\"a.png\">", vec!["a.png"]),
            ("<IMG alt='x > y' SRC = 'a.png' />", vec!["a.png"]),
            ("<img src=a.png>", vec!["a.png"]),
            (
                "<source srcset='a.png 1x, b.png 2x'>",
                vec!["a.png", "b.png"],
            ),
            ("<img src='/a.png'>", vec!["/a.png"]),
            (
                "<img src='https://e.example/a.png' srcset='//e.example/b'>",
                vec![],
            ),
            ("<img srcset='data:image/png;base64,AA 1x'>", vec![]),
            ("<img data-src='a.png' alt='src=b'>", vec![]),
            ("<!-- <img src='a.png'> --><imgx src='a'>", vec![]),
            ("<img src=''>", vec![]),
        ] {
            let found: Vec<String> = html_images(html).into_iter().map(|(_, i)| i).collect();
            assert_eq!(found, images, "{html}");
        }
        assert_eq!(html_images("<p><img src=a>")[0].0, 3);
    }
}
