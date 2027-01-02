//! Why a page, a setting or a file cannot be used. Each is one line of [`super::Problems`].

use std::path::PathBuf;

use crate::equality::YamlError;
use crate::paths::PathError;

use super::config::SETTINGS;

#[derive(Debug)]
pub(super) enum SiteError {
    /// `path` could not be read, written or removed.
    Io {
        path: String,
        source: std::io::Error,
    },
    /// A page that cannot be read; the problem line already names it.
    Page(std::io::Error),
    NotRepositoryRoot {
        root: PathBuf,
    },
    NotListed,
    /// A link that leads to a file git does not list.
    LinkOutside {
        path: String,
    },
    NoSettings(std::io::Error),
    Settings(serde_json::Error),
    /// A Starlight setting the site writes itself.
    ReservedSetting {
        name: &'static str,
        option: &'static str,
    },
    NotAnAddress {
        url: String,
    },
    NoAddress,
    Path(PathError),
    FrontMatter(YamlError),
    FrontMatterNotKeys,
    NotUtf8,
    NoTitle,
    /// A destination of a link or image that the repository does not have.
    Missing {
        destination: String,
    },
}

impl std::fmt::Display for SiteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{path}: {source}"),
            Self::Page(e) => e.fmt(f),
            Self::NotRepositoryRoot { root } => write!(
                f,
                "{} is not the root of a git repository. Run it from there, or set --root to it",
                root.display()
            ),
            Self::NotListed => f.write_str("git could not list the files of the repository"),
            Self::LinkOutside { path } => write!(
                f,
                "{path} is a link to a file outside what git lists, so it is not published"
            ),
            Self::NoSettings(e) => write!(
                f,
                "{SETTINGS}: {e}. This command prepares the site that file describes, so run it in a repository that has one"
            ),
            Self::Settings(e) => write!(f, "{SETTINGS}: {e}"),
            Self::ReservedSetting { name, option } => write!(
                f,
                "{SETTINGS}: `{name}` cannot be a Starlight setting, because the site writes it itself. Use the site's `{option}` option"
            ),
            Self::NotAnAddress { url } => write!(
                f,
                "the site's address {url:?} is not one: write it as https://docs.example.org/ or https://example.org/docs/"
            ),
            Self::NoAddress => f.write_str("the site has no address. Set url to it, or set GITHUB_REPOSITORY to the repository's owner/name, or add an `origin` remote on github.com"),
            Self::Path(e) => e.fmt(f),
            Self::FrontMatter(e) => write!(f, "the front matter is {e}"),
            Self::FrontMatterNotKeys => {
                f.write_str("the front matter is not a list of keys and values")
            }
            Self::NotUtf8 => f.write_str("the page is not UTF-8 text"),
            Self::NoTitle => f.write_str(
                "the page has no title. Start it with a level-one heading (# Title), or set title in its front matter",
            ),
            Self::Missing { destination } => {
                write!(f, "{destination} is not a file or folder of the repository")
            }
        }
    }
}

impl std::error::Error for SiteError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } | Self::NoSettings(source) | Self::Page(source) => Some(source),
            Self::Settings(e) => Some(e),
            Self::Path(e) => Some(e),
            Self::FrontMatter(e) => Some(e),
            Self::NotRepositoryRoot { .. }
            | Self::NotListed
            | Self::LinkOutside { .. }
            | Self::ReservedSetting { .. }
            | Self::NotAnAddress { .. }
            | Self::NoAddress
            | Self::FrontMatterNotKeys
            | Self::NotUtf8
            | Self::NoTitle
            | Self::Missing { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    #[test]
    fn a_wrapped_error_is_the_source() {
        let error = SiteError::Io {
            path: "a".into(),
            source: std::io::Error::other("boom"),
        };
        assert_eq!(error.to_string(), "a: boom");
        assert_eq!(error.source().unwrap().to_string(), "boom");
        let settings = SiteError::NoSettings(std::io::Error::other("gone"));
        assert_eq!(settings.source().unwrap().to_string(), "gone");
        let json = serde_json::from_str::<u8>("x").unwrap_err();
        assert!(SiteError::Settings(json).source().is_some());
        let path = crate::paths::resolve_inside(std::path::Path::new("."), "").unwrap_err();
        assert!(SiteError::Path(path).source().is_some());
        let yaml = crate::equality::parse_yaml("a: [").unwrap_err();
        assert!(SiteError::FrontMatter(yaml).source().is_some());
        assert!(SiteError::NotUtf8.source().is_none());
    }
}
