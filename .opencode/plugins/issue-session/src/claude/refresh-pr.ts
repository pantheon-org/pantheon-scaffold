import { prForBranch } from "../core/gh/pr-for-branch"
import { prView } from "../core/gh/pr-view"
import { hasUpstream } from "../core/git/has-upstream"
import { issueFromBranch } from "../core/issue/issue-from-branch"
import type { Binding } from "../core/types"
import { mergedNote } from "./merged-note"
import type { ClaudeDeps, SessionFacts } from "./types"

/**
 * Brings the binding's pull request up to date: finds the PR of the issue branch while none is
 * known and the branch is pushed, and reads the state of an open one, noting a merge.
 */
export const refreshPr = async (
  binding: Binding,
  facts: SessionFacts,
  deps: ClaudeDeps,
): Promise<{ binding: Binding; notes: string[] }> => {
  const { branch } = facts
  if (binding.pr === undefined) {
    const onIssueBranch = branch !== undefined && issueFromBranch(branch, facts.types) === binding.issue
    const pushed = onIssueBranch && (await hasUpstream(deps.run, facts.worktree))
    const found = pushed ? await prForBranch(deps.run, facts.worktree, branch, deps.env) : undefined
    if (!found) return { binding, notes: [] }
    const next = { ...binding, pr: found.pr, prState: found.state }
    return { binding: next, notes: found.state === "MERGED" ? [mergedNote(binding.issue, found.pr)] : [] }
  }
  if (binding.prState !== "OPEN") return { binding, notes: [] }
  const view = await prView(deps.run, facts.worktree, binding.pr, deps.env)
  if (!view || view.state === "OPEN") return { binding, notes: [] }
  const notes = view.state === "MERGED" ? [mergedNote(binding.issue, binding.pr)] : []
  return { binding: { ...binding, prState: view.state }, notes }
}
