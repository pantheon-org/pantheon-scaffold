import { bindingPath } from "../binding/binding-path"
import { readBinding } from "../binding/read-binding"
import { commonDir } from "../git/common-dir"
import { currentBranch } from "../git/current-branch"
import { readCommitTypes } from "../issue/read-commit-types"
import type { Run, SessionFacts } from "../types"

/** A session's worktree, branch, branch types and binding, or `undefined` outside a git repository. */
export const sessionFacts = async (run: Run, worktree: string, sessionId: string): Promise<SessionFacts | undefined> => {
  const dir = await commonDir(run, worktree)
  if (dir === undefined) return undefined
  const bindingFile = bindingPath(dir, sessionId)
  const [branch, types, binding] = await Promise.all([
    currentBranch(run, worktree),
    readCommitTypes(worktree),
    readBinding(bindingFile),
  ])
  return { worktree, branch, types, bindingFile, binding }
}
