# Scenario 1: A ready Spike with all four lenses

## User Prompt

Review this completed Spike before I accept it and turn it into an ADR. Treat the quoted body
as the artifact, pinned at commit `e7866be`.

> **Spike #900 — Cache the rendered package in CI**
>
> ## Questions to answer
>
> 1. Does caching the package folder cut CI time?
> 2. What security exposure does the cache add?
>
> ## Evidence
>
> - Three runs on PR #880 at `e7866be` took 41s to render without a warm cache and 22s with
>   one.
> - The cache key is the hash of `pkl/PklProject` and `pkl/PklProject.pkl`; restore keys are
>   exact-match only.
> - The cache step uses a full-SHA-pinned action, read-only permissions and no secrets.
> - Removing the cache step restores the previous behaviour; no files outside the workflow
>   change.
>
> ## Recommendation
>
> Add the package cache to the rendered workflow with the exact key, pinned action and
> read-only permissions described above. The consumer impact is one workflow change, enforced
> by `check`, with an upgrade note in `docs/adopting.md`.
