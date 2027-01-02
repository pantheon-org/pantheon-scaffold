//! Where a link or an image of a page leads once the page is on the site.

use std::collections::BTreeMap;

use super::address::{Site, decode, encode};
use super::error::SiteError;
use super::files::Files;

/// The folder of the copied images, beside the prepared pages. Astro takes no page from a folder that starts with `_`.
pub(super) const IMAGES: &str = "_images";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Link,
    Image,
}

/// What becomes of a destination.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Target {
    /// It is an address already, or a place on the same page.
    Unchanged,
    Address(String),
    /// A file of the repository, to copy, and its address from the page.
    Image {
        file: String,
        address: String,
    },
}

/// The facts every destination is resolved against.
#[derive(Debug)]
pub(super) struct Resolver<'a> {
    pub(super) files: &'a Files,
    /// The address of each published page, by its path in the repository.
    pub(super) slugs: &'a BTreeMap<String, String>,
    pub(super) site: &'a Site,
    /// `owner/name`
    pub(super) repository: &'a str,
}

/// Whether a destination names its own site, or its own data, rather than a file.
pub(super) fn is_elsewhere(destination: &str) -> bool {
    let scheme = destination.split_once(':').map(|(scheme, _)| scheme);
    destination.starts_with("//")
        || scheme.is_some_and(|s| {
            s.starts_with(|c: char| c.is_ascii_alphabetic())
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
        })
}

/// The path from the repository's root of `path` as written on the page `from`, or `None` when it leads out of the repository.
fn inside(from: &str, path: &str) -> Option<String> {
    let folder = from.rsplit_once('/').map_or("", |(folder, _)| folder);
    // GitHub reads a leading slash as the root of the repository.
    let start = if path.starts_with('/') { "" } else { folder };
    let mut parts: Vec<&str> = Vec::new();
    for part in start.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

impl Resolver<'_> {
    /// Resolves what the page at `from` says, or says why it cannot.
    pub(super) fn resolve(
        &self,
        from: &str,
        destination: &str,
        kind: Kind,
    ) -> Result<Target, SiteError> {
        let end = destination.find(['?', '#']).unwrap_or(destination.len());
        let (path, suffix) = destination.split_at(end);
        if is_elsewhere(destination) || path.is_empty() {
            return Ok(Target::Unchanged);
        }
        let missing = || SiteError::Missing {
            destination: destination.to_owned(),
        };
        let file = inside(from, &decode(path)).ok_or_else(missing)?;
        if kind == Kind::Image {
            return if self.files.is_file(&file) {
                let address = self.image_address(from, &file);
                Ok(Target::Image { file, address })
            } else {
                Err(missing())
            };
        }
        let fragment = suffix.find('#').map_or("", |at| &suffix[at..]);
        if let Some(slug) = self.page_at(&file) {
            return Ok(Target::Address(format!(
                "{}{fragment}",
                self.site.page(slug)
            )));
        }
        let view = if self.files.is_file(&file) {
            "blob"
        } else if self.files.is_folder(&file) {
            "tree"
        } else {
            return Err(missing());
        };
        let address = self.on_github(view, &file);
        Ok(Target::Address(format!("{address}{suffix}")))
    }

    /// The address of the page a path stands for: the page itself, or the one that opens its folder.
    fn page_at(&self, path: &str) -> Option<&String> {
        let folder = if path.is_empty() {
            String::new()
        } else {
            format!("{path}/")
        };
        self.slugs
            .get(path)
            .or_else(|| self.slugs.get(&format!("{folder}README.md")))
            .or_else(|| self.slugs.get(&format!("{folder}index.md")))
    }

    /// Where GitHub shows (`blob`, `tree`) or edits (`edit`) a path of the repository.
    pub(super) fn on_github(&self, view: &str, path: &str) -> String {
        let address = format!(
            "https://github.com/{}/{view}/main/{}",
            self.repository,
            encode(path)
        );
        address.trim_end_matches('/').to_owned()
    }

    /// The way from the prepared page to the copied image.
    fn image_address(&self, from: &str, file: &str) -> String {
        let depth = self
            .slugs
            .get(from)
            .map_or(0, |slug| slug.matches('/').count());
        format!("./{}{IMAGES}/{}", "../".repeat(depth), encode(file))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::git_repo;

    /// Resolves each destination, written on the page beside it, in one repository.
    fn resolved(kind: Kind, links: &[(&str, &str)]) -> Vec<Result<Target, SiteError>> {
        let repo = git_repo(&[
            ("README.md", ""),
            ("LICENSE", ""),
            ("docs/a.md", ""),
            ("docs/a b.png", ""),
            ("docs/in/README.md", ""),
            ("docs/in/deep/c.md", ""),
            ("docs/idx/index.md", ""),
            ("src/lib.rs", ""),
        ]);
        let slugs = [
            ("README.md", ""),
            ("docs/a.md", "a"),
            ("docs/in/README.md", "in"),
            ("docs/in/deep/c.md", "in/deep/c"),
            ("docs/idx/index.md", "idx"),
        ]
        .map(|(path, slug)| (path.to_owned(), slug.to_owned()))
        .into();
        let resolver = Resolver {
            files: &Files::of(&repo.root).unwrap(),
            slugs: &slugs,
            site: &Site::at("https://e.example/x").unwrap(),
            repository: "o/r",
        };
        links
            .iter()
            .map(|(from, link)| resolver.resolve(from, link, kind))
            .collect()
    }

    #[test]
    fn an_address_or_a_place_on_the_page_is_left_alone() {
        let same = [
            "https://e.example/a",
            "mailto:a@e.example",
            "//e.example",
            "#part",
            "?q",
            "",
            "data:x",
        ];
        let found = resolved(Kind::Link, &same.map(|link| ("docs/a.md", link)));
        for (link, target) in same.iter().zip(found) {
            assert_eq!(target.unwrap(), Target::Unchanged, "{link}");
        }
    }

    #[test]
    fn a_colon_later_in_a_path_is_no_scheme() {
        for path in ["a/b:c", "1a:b", ":a", "a b:c", "a_b:c"] {
            assert!(!is_elsewhere(path), "{path}");
        }
        assert!(is_elsewhere("svn+ssh-1.0:x"));
    }

    #[test]
    fn a_link_leads_to_the_page_or_to_github() {
        let cases = [
            (("README.md", "docs/a.md#one"), "/x/a/#one"),
            (("README.md", "docs/a.md?plain=1#one"), "/x/a/#one"),
            (("docs/a.md", "../README.md"), "/x/"),
            (("docs/a.md", ".."), "/x/"),
            (("docs/a.md", "/docs/a.md"), "/x/a/"),
            (("docs/a.md", "in/"), "/x/in/"),
            (("docs/a.md", "./idx"), "/x/idx/"),
            (
                ("docs/a.md", "a%20b.png"),
                "https://github.com/o/r/blob/main/docs/a%20b.png",
            ),
            (
                ("docs/a.md", "../src/lib.rs?plain=1#L2"),
                "https://github.com/o/r/blob/main/src/lib.rs?plain=1#L2",
            ),
            (
                ("docs/a.md", "../src/"),
                "https://github.com/o/r/tree/main/src",
            ),
            (("docs/a.md", "."), "https://github.com/o/r/tree/main/docs"),
        ];
        let found = resolved(Kind::Link, &cases.map(|(link, _)| link));
        for ((link, address), target) in cases.iter().zip(found) {
            assert_eq!(
                target.unwrap(),
                Target::Address((*address).to_owned()),
                "{link:?}"
            );
        }
    }

    #[test]
    fn an_image_is_reached_from_the_folder_of_the_prepared_page() {
        let cases = [
            (("README.md", "docs/a%20b.png"), "./_images/docs/a%20b.png"),
            (
                ("docs/in/README.md", "../a%20b.png?raw=true"),
                "./_images/docs/a%20b.png",
            ),
            (
                ("docs/in/deep/c.md", "/docs/a b.png"),
                "./../../_images/docs/a%20b.png",
            ),
        ];
        let found = resolved(Kind::Image, &cases.map(|(link, _)| link));
        for ((link, address), target) in cases.iter().zip(found) {
            let image = Target::Image {
                file: "docs/a b.png".to_owned(),
                address: (*address).to_owned(),
            };
            assert_eq!(target.unwrap(), image, "{link:?}");
        }
    }

    #[test]
    fn what_is_not_in_the_repository_is_named_as_written() {
        for (kind, missing) in [
            (Kind::Link, ["none.md#x", "../../out.md"]),
            (Kind::Image, ["none.png", "in"]),
        ] {
            let found = resolved(kind, &missing.map(|link| ("docs/a.md", link)));
            for (link, target) in missing.iter().zip(found) {
                let error = format!("{link} is not a file or folder of the repository");
                assert_eq!(target.unwrap_err().to_string(), error);
            }
        }
    }
}
