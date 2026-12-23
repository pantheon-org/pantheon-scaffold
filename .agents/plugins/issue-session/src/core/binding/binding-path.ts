import { join } from "node:path"

/**
 * Where a session's binding lives: `<git common dir>/issue-sessions/<session id>.json`. The common
 * directory is shared by every worktree, outside the tree, so the record is never committed and
 * outlives a removed worktree. Characters outside `[A-Za-z0-9_-]` in the id become `_`.
 */
export const bindingPath = (commonDir: string, sessionId: string): string =>
  join(commonDir, "issue-sessions", `${sessionId.replace(/[^A-Za-z0-9_-]/g, "_")}.json`)
