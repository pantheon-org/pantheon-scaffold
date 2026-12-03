# Commits

Commit small and atomically: one commit per related change, and a commit that leaves the repository coherent. A feature and its tests, the docs it changes and any rendered files belong together; an unrelated fix, cleanup or formatting change goes in its own commit, before or after. Split a large change into the smallest coherent commits rather than one commit for the whole branch.

The shared agent artifacts are one related change: a rule, skill or agent definition and every pointer or symlink to it go in the same commit, so every agent sees the same version at every commit.

Every commit uses a conventional-commit subject (`type(scope): lowercase summary`) and one reason. If describing a commit needs "and" for unrelated work, split it.

Pull requests are squash-merged, so the PR title is still what lands on `main` and what release-please reads. The small commits are the branch history reviewers read and bisect.
