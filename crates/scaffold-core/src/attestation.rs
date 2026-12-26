//! Who a release's `checksums.txt` must be attested by. `gh attestation verify --repo` alone accepts an attestation made by any
//! workflow of the repository, on any ref; a release is genuine only when `release.yml` attested it on the release's own tag.
//! `upgrade`, `init` and `promote` build their `gh attestation verify` arguments here, so the three cannot disagree.

/// The workflow that builds and attests every release, from the repository root.
use crate::workflow_path;
pub const RELEASE_WORKFLOW: &str = workflow_path!("release.yml");

/// The signer a release attestation must have: the release workflow of `repo`, run on the tag `tag`, and, when the caller
/// knows it, on the commit `source_digest`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseSigner {
    repo: String,
    tag: String,
    source_digest: Option<String>,
}

impl ReleaseSigner {
    /// The release workflow of `repo` on the tag `tag` (for example `v0.8.0`).
    pub fn new(repo: impl Into<String>, tag: impl Into<String>) -> Self {
        Self {
            repo: repo.into(),
            tag: tag.into(),
            source_digest: None,
        }
    }

    /// Also requires the attestation to name the commit `sha`, for a caller that knows which commit the release was built from.
    #[must_use]
    pub fn with_source_digest(mut self, sha: impl Into<String>) -> Self {
        self.source_digest = Some(sha.into());
        self
    }

    /// The repository the release belongs to, as `owner/name`.
    pub fn repo(&self) -> &str {
        &self.repo
    }

    /// The release tag the attestation must have been made on.
    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// The arguments that follow the file in `gh attestation verify <file>`.
    pub fn gh_args(&self) -> Vec<String> {
        let mut args = vec![
            "--repo".to_owned(),
            self.repo.clone(),
            "--signer-workflow".to_owned(),
            format!("{}/{RELEASE_WORKFLOW}", self.repo),
            "--source-ref".to_owned(),
            format!("refs/tags/{}", self.tag),
            "--deny-self-hosted-runners".to_owned(),
        ];
        if let Some(sha) = &self.source_digest {
            args.extend(["--source-digest".to_owned(), sha.clone()]);
        }
        args
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arguments_pin_the_release_workflow_the_tag_and_github_hosted_runners() {
        let signer = ReleaseSigner::new("o/r", "v1.2.3");
        assert_eq!(
            signer.gh_args(),
            [
                "--repo",
                "o/r",
                "--signer-workflow",
                "o/r/.github/workflows/release.yml",
                "--source-ref",
                "refs/tags/v1.2.3",
                "--deny-self-hosted-runners",
            ]
        );
    }

    #[test]
    fn a_known_commit_is_pinned_as_the_source_digest() {
        let signer = ReleaseSigner::new("o/r", "v1.2.3").with_source_digest("abc123");
        let args = signer.gh_args();
        assert_eq!(args[args.len() - 2..], ["--source-digest", "abc123"]);
        assert_eq!(args.len(), 9);
    }

    #[test]
    fn the_repository_and_the_tag_are_readable() {
        let signer = ReleaseSigner::new("o/r", "v1.2.3");
        assert_eq!((signer.repo(), signer.tag()), ("o/r", "v1.2.3"));
    }
}
