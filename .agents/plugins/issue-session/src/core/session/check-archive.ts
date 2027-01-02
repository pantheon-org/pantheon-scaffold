import { writeBinding } from "../binding/write-binding"
import { archiveVerdict } from "../decide/archive-verdict"
import { prView } from "../gh/pr-view"
import { contextFiles } from "../git/context-files"
import { headCommit } from "../git/head-commit"
import { isDirty } from "../git/is-dirty"
import { notOnRemotes } from "../git/not-on-remotes"
import type { SessionDeps, SessionFacts, Verdict } from "../types"

/**
 * The archive gate: reads the PR, the tree, the remotes and `.context/`, and decides. It fails
 * closed. A pass leaves the binding as it was, because the gate runs before the archive and the
 * archive can still be refused (#902); on a first `.context/` refusal the listed files are saved,
 * so the same list goes through next time.
 */
export const checkArchive = async (facts: SessionFacts, deps: SessionDeps): Promise<Verdict> => {
  const { binding, worktree } = facts
  if (!binding) return { allow: true }
  const [pr, head, dirty, ahead, files] = await Promise.all([
    binding.pr === undefined ? undefined : prView(deps.run, worktree, binding.pr, deps.env),
    headCommit(deps.run, worktree),
    isDirty(deps.run, worktree),
    notOnRemotes(deps.run, worktree),
    contextFiles(worktree),
  ])
  const { verdict, contextListed } = archiveVerdict({ binding, pr, head, dirty, notOnRemotes: ahead, contextFiles: files })
  if (!verdict.allow && contextListed) await writeBinding(facts.bindingFile, { ...binding, contextListed })
  return verdict
}
