import { DISABLE_VARIABLE } from "../../../.agents/plugins/issue-session/src/core/constants"
import { ARCHIVE_TOOL } from "./constants"
import { dispatch } from "./dispatch"
import { readInput } from "./read-input"
import type { ClaudeDeps, HookResult } from "./types"

/**
 * One hook call: read the stdin text, dispatch on the event, and turn the decision into an exit
 * code and output. An error lets the call through with one line on stderr, except in the archive
 * gate, which refuses: losing work is worse than a refused archive.
 */
export const run = async (stdin: string, deps: ClaudeDeps): Promise<HookResult> => {
  if (deps.env[DISABLE_VARIABLE]) return { exitCode: 0 }
  const input = readInput(stdin)
  if (!input) return { exitCode: 0, stderr: "issue-session: could not read the hook input; letting the call through" }
  try {
    return await dispatch(input, deps)
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error)
    if (input.hook_event_name === "PreToolUse" && input.tool_name === ARCHIVE_TOOL) {
      return { exitCode: 2, stderr: `issue-session: the archive gate failed (${message}), so it refuses` }
    }
    return { exitCode: 0, stderr: `issue-session: ${message}; letting the call through` }
  }
}
