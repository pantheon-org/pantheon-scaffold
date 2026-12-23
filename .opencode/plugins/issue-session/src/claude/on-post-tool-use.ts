import { writeBinding } from "../core/binding/write-binding"
import { readCommand } from "../core/command/read-command"
import { bindFrom } from "../core/decide/bind-from"
import { prView } from "../core/gh/pr-view"
import { hookJson } from "./hook-json"
import { mergedNote } from "./merged-note"
import { prFromOutput } from "./pr-from-output"
import { shellCommand } from "./shell-command"
import type { ClaudeDeps, HookInput, HookResult, SessionFacts } from "./types"

/**
 * `PostToolUse` of a shell command: bind after an issue branch was checked out, record the PR a
 * `gh pr create` printed, and note a merge after `gh pr merge`. A hook cannot rename mid-turn, so
 * the agent is told to call `set_session_title`.
 */
export const onPostToolUse = async (input: HookInput, facts: SessionFacts, deps: ClaudeDeps): Promise<HookResult> => {
  const command = shellCommand(input.tool_input)
  const actions = command === undefined ? [] : readCommand(command)
  if (actions.length === 0) return { exitCode: 0 }
  let binding = facts.binding
  const notes: string[] = []
  if (!binding && input.agent_id === undefined && actions.some((action) => action.kind === "branch")) {
    binding = bindFrom(facts.branch, undefined, facts.types)
    if (binding) notes.push(`issue-session: bound to #${binding.issue}. Call set_session_title so the title starts with "#${binding.issue} ".`)
  }
  const created = actions.some((action) => action.kind === "pr-create") ? prFromOutput(input.tool_response) : undefined
  if (binding && created !== undefined) {
    binding = { ...binding, pr: created, prState: "OPEN" }
    notes.push(`issue-session: PR #${created} is open. Call set_session_title so the title ends with " · PR #${created}".`)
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
  const stdout = hookJson(input.hook_event_name, { additionalContext: notes.join("\n") })
  return stdout === undefined ? { exitCode: 0 } : { exitCode: 0, stdout }
}
