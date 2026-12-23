/** How long one git call may take before it counts as failed. */
export const GIT_TIMEOUT_MS = 5_000

/** How long one gh call may take before it counts as failed: it goes over the network. */
export const GH_TIMEOUT_MS = 4_000

/** The types used when `.github/commit-types.txt` cannot be read. */
export const DEFAULT_COMMIT_TYPES: readonly string[] = [
  "build",
  "chore",
  "ci",
  "docs",
  "feat",
  "fix",
  "perf",
  "refactor",
  "revert",
  "style",
  "test",
]

/** The variable that turns every hook of the plugin off. */
export const DISABLE_VARIABLE = "ISSUE_SESSION_DISABLE"
