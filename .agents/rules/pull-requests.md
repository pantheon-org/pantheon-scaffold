# Pull requests

Open pull requests from `.github/pull_request_template.md` and keep its three headings, `## What`, `## Why` and `## Notes`, in that order. Use a conventional-commit title (`type(scope): lowercase summary`). Put verification evidence and anything left for later under Notes, and end with `Refs #N` for partial work or `Closes #N` when the pull request finishes the issue.

The number is the issue this pull request actually addresses. Do not use the line as an umbrella for the session, and do not put another pull request's number in the body: the review bot reads every `#N` in the description as this pull request's ticket and reports everything that ticket asks for as non-compliant. A pull request with no issue ends without the line; cross-reference another pull request by title or URL.

Pull requests are squash-merged, so the title becomes the commit message on `main` and is what release-please reads to pick the version bump and write the changelog. Allowed types are in `.github/commit-types.txt`, which the title workflow copies into a regex and `.github/scripts/check-commit-types.sh` keeps in step. Releases are described in `docs/release-process.md`.

Write commit messages, pull request descriptions and comments without an agent session link, session ID or session trailer.
