import { writeBinding } from "../binding/write-binding"
import { readCommand } from "../command/read-command"
import { bindFrom } from "../decide/bind-from"
import { prView } from "../gh/pr-view"
import type { Binding, SessionDeps, SessionFacts } from "../types"
import { mergedNote } from "./merged-note"
import { prFromOutput } from "./pr-from-output"

/**
 * After a shell command ran: bind once an issue branch is checked out, record the PR a
 * `gh pr create` printed, and note a merge after `gh pr merge`. A subagent never binds. Returns
 * the binding as it now stands and what to tell the agent; the binding is saved when it changed.
 */
export const afterCommand = async (
  command: string,
  output: unknown,
  facts: SessionFacts,
  deps: SessionDeps & { readonly subagent: boolean },
): Promise<{ binding: Binding | undefined; notes: string[] }> => {
  const actions = readCommand(command)
  let binding = facts.binding
  const notes: string[] = []
  if (!binding && !deps.subagent && actions.some((action) => action.kind === "branch")) {
    binding = bindFrom(facts.branch, undefined, facts.types)
    if (binding) notes.push(`issue-session: bound to #${binding.issue}; the title should start with "#${binding.issue} ".`)
  }
  const created = actions.some((action) => action.kind === "pr-create") ? prFromOutput(output) : undefined
  if (binding && created !== undefined) {
    binding = { ...binding, pr: created, prState: "OPEN" }
    notes.push(`issue-session: PR #${created} is open; the title should end with " · PR #${created}".`)
  }
  const merge = actions.find((action) => action.kind === "pr-merge")
  const mergedPr = merge?.kind === "pr-merge" ? (merge.pr ?? binding?.pr) : undefined
  if (binding && mergedPr !== undefined) {
    const view = await prView(deps.run, facts.worktree, mergedPr, deps.env)
    if (view?.state === "MERGED") {
      binding = { ...binding, pr: mergedPr, prState: "MERGED" }
      notes.push(mergedNote(binding.issue, mergedPr))
    }
  }
  if (binding && binding !== facts.binding) await writeBinding(facts.bindingFile, binding)
  return { binding, notes }
}
