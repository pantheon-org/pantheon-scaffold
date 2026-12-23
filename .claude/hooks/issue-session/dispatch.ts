import { onBoundary } from "./on-boundary"
import { onPostToolUse } from "./on-post-tool-use"
import { onPreToolUse } from "./on-pre-tool-use"
import { sessionFacts } from "../../../.agents/plugins/issue-session/src/core/session/session-facts"
import type { ClaudeDeps, HookInput, HookResult } from "./types"

/** Sends one hook event to its handler; outside a git repository, and for any other event, it does nothing. */
export const dispatch = async (input: HookInput, deps: ClaudeDeps): Promise<HookResult> => {
  const facts = await sessionFacts(deps.run, input.cwd, input.session_id)
  if (!facts) return { exitCode: 0 }
  switch (input.hook_event_name) {
    case "SessionStart":
    case "UserPromptSubmit":
      return onBoundary(input, facts, deps)
    case "PreToolUse":
      return onPreToolUse(input, facts, deps)
    case "PostToolUse":
      return onPostToolUse(input, facts, deps)
    default:
      return { exitCode: 0 }
  }
}
