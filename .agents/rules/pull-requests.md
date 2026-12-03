# Pull requests

Open pull requests from `.github/pull_request_template.md` and keep its three headings, `## What`, `## Why` and `## Notes`, in that order. Use a conventional-commit title (`type(scope): lowercase summary`). Put verification evidence and anything left for later under Notes, and end with `Refs #N` for partial work or `Closes #N` when the pull request finishes the issue.

Pull requests are squash-merged, so the title becomes the commit message on `main` and is what release-please reads to pick the version bump and write the changelog. Allowed types are in `.github/commit-types.txt`, which the title workflow copies into a regex and `.github/scripts/check-commit-types.sh` keeps in step. Releases are described in `docs/release-process.md`.

Write commit messages, pull request descriptions and comments without an agent session link, session ID or session trailer.
