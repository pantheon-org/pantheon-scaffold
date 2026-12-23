import { writeBinding } from "../core/binding/write-binding"
import { bindFrom } from "../core/decide/bind-from"
import { wantedTitle } from "../core/decide/wanted-title"
import { hookJson } from "./hook-json"
import { refreshPr } from "./refresh-pr"
import type { ClaudeDeps, HookInput, HookResult, SessionFacts } from "./types"

/**
 * `SessionStart` and `UserPromptSubmit`, the two events whose output can set the title: bind the
 * session if it is not yet, bring its PR up to date, and set the title when it differs. A subagent
 * is never bound or renamed. A title is set only when the input carries the current one.
 */
export const onBoundary = async (input: HookInput, facts: SessionFacts, deps: ClaudeDeps): Promise<HookResult> => {
  if (input.agent_id !== undefined) return { exitCode: 0 }
  const existing = facts.binding
  const start = existing ?? bindFrom(facts.branch, input.session_title, facts.types)
  if (!start) return { exitCode: 0 }
  const { binding, notes } = await refreshPr(start, facts, deps)
  if (binding !== existing) await writeBinding(facts.bindingFile, binding)
  const context = [...notes]
  if (input.hook_event_name === "SessionStart") {
    context.unshift(`issue-session: this session is bound to #${binding.issue} (${facts.bindingFile}).`)
  }
  const sessionTitle =
    typeof input.session_title === "string" ? wantedTitle(binding, input.session_title, facts.branch) : undefined
  const stdout = hookJson(input.hook_event_name, { additionalContext: context.join("\n"), sessionTitle })
  return stdout === undefined ? { exitCode: 0 } : { exitCode: 0, stdout }
}
