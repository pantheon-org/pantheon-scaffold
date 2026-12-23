import { checkCommand } from "../../../.agents/plugins/issue-session/src/core/session/check-command"
import type { SessionFacts } from "../../../.agents/plugins/issue-session/src/core/types"
import { ARCHIVE_TOOL, SHELL_TOOL } from "./constants"
import { gateArchive } from "./gate-archive"
import { shellCommand } from "../../../.agents/plugins/issue-session/src/core/command/shell-command"
import type { ClaudeDeps, HookInput, HookResult } from "./types"

/**
 * `PreToolUse`: refuse a shell command that works on another issue's branch (exit 2, the reason on
 * stderr for Claude), and gate archiving this session. Another session's archive is the user's call.
 */
export const onPreToolUse = async (input: HookInput, facts: SessionFacts, deps: ClaudeDeps): Promise<HookResult> => {
  if (input.tool_name === ARCHIVE_TOOL) {
    const target = (input.tool_input as { session_id?: unknown } | undefined)?.session_id
    return target === "self" ? gateArchive(facts, deps) : { exitCode: 0 }
  }
  const command = input.tool_name === SHELL_TOOL ? shellCommand(input.tool_input) : undefined
  if (command === undefined) return { exitCode: 0 }
  const verdict = await checkCommand(command, facts, deps)
  return verdict.allow ? { exitCode: 0 } : { exitCode: 2, stderr: verdict.reason }
}
