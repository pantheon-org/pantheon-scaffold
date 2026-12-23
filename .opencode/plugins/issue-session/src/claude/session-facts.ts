import { bindingPath } from "../core/binding/binding-path"
import { readBinding } from "../core/binding/read-binding"
import { commonDir } from "../core/git/common-dir"
import { currentBranch } from "../core/git/current-branch"
import { readCommitTypes } from "../core/issue/read-commit-types"
import type { ClaudeDeps, HookInput, SessionFacts } from "./types"

/** The session's worktree, branch, branch types and binding, or `undefined` outside a git repository. */
export const sessionFacts = async (input: HookInput, deps: ClaudeDeps): Promise<SessionFacts | undefined> => {
  const dir = await commonDir(deps.run, input.cwd)
  if (dir === undefined) return undefined
  const bindingFile = bindingPath(dir, input.session_id)
  const [branch, types, binding] = await Promise.all([
    currentBranch(deps.run, input.cwd),
    readCommitTypes(input.cwd),
    readBinding(bindingFile),
  ])
  return { worktree: input.cwd, branch, types, bindingFile, binding }
}
