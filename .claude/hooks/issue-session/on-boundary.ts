import { atBoundary } from "../../../.agents/plugins/issue-session/src/core/session/at-boundary"
import type { SessionFacts } from "../../../.agents/plugins/issue-session/src/core/types"
import { hookJson } from "./hook-json"
import type { ClaudeDeps, HookInput, HookResult } from "./types"

/**
 * `SessionStart` and `UserPromptSubmit`, the two events whose output can set the title. A subagent
 * is never bound or renamed. A title is set only when the input carries the current one.
 */
export const onBoundary = async (input: HookInput, facts: SessionFacts, deps: ClaudeDeps): Promise<HookResult> => {
  if (input.agent_id !== undefined) return { exitCode: 0 }
  const title = typeof input.session_title === "string" ? input.session_title : undefined
  const { binding, notes, title: sessionTitle } = await atBoundary(title, facts, deps)
  if (!binding) return { exitCode: 0 }
  const context =
    input.hook_event_name === "SessionStart"
      ? [`issue-session: this session is bound to #${binding.issue} (${facts.bindingFile}).`, ...notes]
      : notes
  const stdout = hookJson(input.hook_event_name, { additionalContext: context.join("\n"), sessionTitle })
  return stdout === undefined ? { exitCode: 0 } : { exitCode: 0, stdout }
}
