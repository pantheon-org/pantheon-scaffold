import { readCommand } from "../core/command/read-command"
import { checkAction } from "../core/decide/check-action"
import { currentBranch } from "../core/git/current-branch"
import { ARCHIVE_TOOL, SHELL_TOOL } from "./constants"
import { gateArchive } from "./gate-archive"
import { shellCommand } from "./shell-command"
import type { ClaudeDeps, HookInput, HookResult, SessionFacts } from "./types"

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
  if (command === undefined || !facts.binding) return { exitCode: 0 }
  for (const action of readCommand(command)) {
    const dir = action.kind === "branch" ? action.dir : undefined
    const branch = dir === undefined ? facts.branch : await currentBranch(deps.run, dir)
    const verdict = checkAction(action, { ...facts, currentBranch: branch })
    if (!verdict.allow) return { exitCode: 2, stderr: verdict.reason }
  }
  return { exitCode: 0 }
}
