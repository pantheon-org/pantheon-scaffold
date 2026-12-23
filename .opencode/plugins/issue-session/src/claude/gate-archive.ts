import { removeBinding } from "../core/binding/remove-binding"
import { writeBinding } from "../core/binding/write-binding"
import { archiveVerdict } from "../core/decide/archive-verdict"
import { prView } from "../core/gh/pr-view"
import { contextFiles } from "../core/git/context-files"
import { headCommit } from "../core/git/head-commit"
import { isDirty } from "../core/git/is-dirty"
import { notOnRemotes } from "../core/git/not-on-remotes"
import type { ClaudeDeps, HookResult, SessionFacts } from "./types"

/**
 * The archive gate for this session (`archive_session` with `"self"`). It fails closed: a read that
 * fails is a reason to refuse. On a pass the binding is removed, as the session is going.
 */
export const gateArchive = async (facts: SessionFacts, deps: ClaudeDeps): Promise<HookResult> => {
  const { binding, worktree } = facts
  if (!binding) return { exitCode: 0 }
  const [pr, head, dirty, ahead, files] = await Promise.all([
    binding.pr === undefined ? undefined : prView(deps.run, worktree, binding.pr, deps.env),
    headCommit(deps.run, worktree),
    isDirty(deps.run, worktree),
    notOnRemotes(deps.run, worktree),
    contextFiles(worktree),
  ])
  const { verdict, contextListed } = archiveVerdict({ binding, pr, head, dirty, notOnRemotes: ahead, contextFiles: files })
  if (verdict.allow) {
    await removeBinding(facts.bindingFile)
    return { exitCode: 0 }
  }
  if (contextListed) await writeBinding(facts.bindingFile, { ...binding, contextListed })
  return { exitCode: 2, stderr: verdict.reason }
}
