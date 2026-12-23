import { shellCommand } from "../../../../.agents/plugins/issue-session/src/core/command/shell-command"
import { checkCommand } from "../../../../.agents/plugins/issue-session/src/core/session/check-command"
import { sessionFacts } from "../../../../.agents/plugins/issue-session/src/core/session/session-facts"
import type { SessionDeps, Verdict } from "../../../../.agents/plugins/issue-session/src/core/types"
import { SHELL_TOOLS } from "./constants"
import { ownerSession } from "./owner-session"
import { report } from "./report"
import type { ExecuteBefore, PluginContext } from "./types"

/** Refuses, by throwing, a shell command that works on another issue's branch. Its own failures let the call through. */
export const onExecuteBefore = async (ctx: PluginContext, deps: SessionDeps, event: ExecuteBefore): Promise<void> => {
  const command = SHELL_TOOLS.has(event.tool) ? shellCommand(event.input) : undefined
  if (command === undefined) return
  let verdict: Verdict = { allow: true }
  try {
    const owner = await ownerSession(ctx, event.sessionID)
    const facts = await sessionFacts(deps.run, ctx.location.directory, owner.id)
    if (facts) verdict = await checkCommand(command, facts, deps)
  } catch (error) {
    report(error)
  }
  if (!verdict.allow) throw new Error(verdict.reason)
}
