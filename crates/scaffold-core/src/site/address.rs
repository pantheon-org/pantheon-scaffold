//! Addresses: where the site is, where a page is on it, and where a file is on GitHub.

use regex::Regex;

/// The site's address, in the two parts Astro asks for.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Site {
    /// `https://owner.github.io`
    pub(super) origin: String,
    /// `/repository/`: it starts and ends with a slash.
    pub(super) base: String,
}

impl Site {
    /// The site at an address a person wrote.
    pub(super) fn at(url: &str) -> Result<Self, String> {
        let shape = Regex::new(r"^(https?://[^/?#\s]+)(/[^?#\s]*)?$").expect("a valid pattern");
        let parts = shape.captures(url).ok_or_else(|| {
            format!("the site's address {url:?} is not one: write it as https://docs.example.org/ or https://example.org/docs/")
        })?;
        let path = parts.get(2).map_or("", |p| p.as_str()).trim_matches('/');
        Ok(Self {
            origin: parts[1].to_owned(),
            base: if path.is_empty() {
                "/".to_owned()
            } else {
                format!("/{path}/")
            },
        })
    }

    /// The address GitHub Pages gives a repository named `owner/name`.
    pub(super) fn on_github_pages(repository: &str) -> Self {
        let (owner, name) = repository.split_once('/').unwrap_or((repository, ""));
        let host = format!("{}.github.io", owner.to_lowercase());
        Self {
            base: if name.to_lowercase() == host {
                "/".to_owned()
            } else {
                format!("/{name}/")
            },
            origin: format!("https://{host}"),
        }
    }

    /// The address of a page, without the origin.
    pub(super) fn page(&self, slug: &str) -> String {
        format!("{}{}", self.base, under(slug))
    }
}

/// A page's address below the site's own: `guide/set-up/`, or nothing for the first page.
pub(super) fn under(slug: &str) -> String {
    if slug.is_empty() {
        String::new()
    } else {
        format!("{}/", encode(slug))
    }
}

/// The address of a page from its path in the repository. `README.md` and `index.md` take their folder's address.
pub(super) fn slug_of(path: &str) -> String {
    let path = path.to_lowercase();
    let path = path.strip_prefix("docs/").unwrap_or(&path);
    let path = path.strip_suffix(".md").unwrap_or(path);
    let path = match path.rsplit_once('/') {
        Some((folder, "readme" | "index")) => folder,
        None if matches!(path, "readme" | "index") => "",
        _ => path,
    };
    let mut slug = String::new();
    let mut replaced = false;
    for c in path.chars() {
        let kept = c.is_alphabetic() || c.is_ascii_digit() || matches!(c, '_' | '-' | '/');
        if kept {
            slug.push(c);
        } else if !replaced {
            slug.push('-');
        }
        replaced = !kept;
    }
    slug
}

/// Percent-encodes a path, leaving the slashes.
pub(super) fn encode(path: &str) -> String {
    path.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Undoes percent-encoding. A `%` that starts no code stands for itself.
pub(super) fn decode(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('%') {
        bytes.extend_from_slice(before.as_bytes());
        let code = after
            .get(..2)
            .filter(|code| code.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|code| u8::from_str_radix(code, 16).ok());
        if let Some(byte) = code {
            bytes.push(byte);
            rest = &after[2..];
        } else {
            bytes.push(b'%');
            rest = after;
        }
    }
    bytes.extend_from_slice(rest.as_bytes());
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(origin: &str, base: &str) -> Site {
        Site {
            origin: origin.into(),
            base: base.into(),
        }
    }

    #[test]
    fn a_written_address_is_split_into_origin_and_base() {
        for (url, origin, base) in [
            ("https://docs.example.org", "https://docs.example.org", "/"),
            ("https://docs.example.org/", "https://docs.example.org", "/"),
            (
                "http://localhost:4321/a/b",
                "http://localhost:4321",
                "/a/b/",
            ),
            ("https://example.org/docs/", "https://example.org", "/docs/"),
        ] {
            assert_eq!(Site::at(url), Ok(site(origin, base)), "{url}");
        }
    }

    #[test]
    fn what_is_not_an_address_is_refused() {
        for url in [
            "",
            "docs.example.org",
            "https://",
            "https://a.example/?q",
            "ftp://a.example/",
        ] {
            let error = Site::at(url).unwrap_err();
            assert!(error.contains(&format!("{url:?}")), "{error}");
        }
    }

    #[test]
    fn github_pages_puts_a_repository_under_its_name() {
        assert_eq!(
            Site::on_github_pages("Example-Org/Plain"),
            site("https://example-org.github.io", "/Plain/")
        );
        assert_eq!(
            Site::on_github_pages("Example-Org/example-org.GitHub.io"),
            site("https://example-org.github.io", "/")
        );
    }

    #[test]
    fn a_page_is_below_the_base() {
        let site = site("https://a.example", "/x/");
        assert_eq!(site.page(""), "/x/");
        assert_eq!(site.page("guide/one"), "/x/guide/one/");
        assert_eq!(site.page("ü"), "/x/%C3%BC/");
    }

    #[test]
    fn an_address_comes_from_the_path() {
        for (path, slug) in [
            ("docs/index.md", ""),
            ("README.md", ""),
            ("docs/README.md", ""),
            ("docs/adr/README.md", "adr"),
            ("docs/adr/Index.md", "adr"),
            ("docs/adr/0001-A b.. c.md", "adr/0001-a-b-c"),
            ("docs/a_b--c.md", "a_b--c"),
            ("docs/my-readme.md", "my-readme"),
            ("notes/docs/a.md", "notes/docs/a"),
            ("docs/Überblick 2.md", "überblick-2"),
            ("docs/v1.2.md", "v1-2"),
        ] {
            assert_eq!(slug_of(path), slug, "{path}");
        }
    }

    #[test]
    fn encoding_is_undone_by_decoding() {
        assert_eq!(encode("a b/(c)%.md"), "a%20b/%28c%29%25.md");
        assert_eq!(decode("a%20b/%28c%29%25.md"), "a b/(c)%.md");
        assert_eq!(decode("%C3%bc"), "ü");
        for odd in ["100%", "%zz", "%1", "%+1", "a%ü"] {
            assert_eq!(decode(odd), odd);
        }
    }
}
