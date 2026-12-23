import { afterCommand } from "../../../.agents/plugins/issue-session/src/core/session/after-command"
import type { SessionFacts } from "../../../.agents/plugins/issue-session/src/core/types"
import { hookJson } from "./hook-json"
import { shellCommand } from "../../../.agents/plugins/issue-session/src/core/command/shell-command"
import type { ClaudeDeps, HookInput, HookResult } from "./types"

/**
 * `PostToolUse` of a shell command. A hook cannot rename a session mid-turn, so a note about the
 * title asks the agent to call `set_session_title`.
 */
export const onPostToolUse = async (input: HookInput, facts: SessionFacts, deps: ClaudeDeps): Promise<HookResult> => {
  const command = shellCommand(input.tool_input)
  if (command === undefined) return { exitCode: 0 }
  const subagent = input.agent_id !== undefined
  const { notes } = await afterCommand(command, input.tool_response, facts, { ...deps, subagent })
  const context = notes.map((note) => (note.includes("the title should") ? `${note} Call set_session_title now.` : note))
  const stdout = hookJson(input.hook_event_name, { additionalContext: context.join("\n") })
  return stdout === undefined ? { exitCode: 0 } : { exitCode: 0, stdout }
}
