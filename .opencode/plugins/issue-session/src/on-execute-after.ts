import { shellCommand } from "../../../../.agents/plugins/issue-session/src/core/command/shell-command"
import { afterCommand } from "../../../../.agents/plugins/issue-session/src/core/session/after-command"
import { sessionFacts } from "../../../../.agents/plugins/issue-session/src/core/session/session-facts"
import type { SessionDeps } from "../../../../.agents/plugins/issue-session/src/core/types"
import { SHELL_TOOLS } from "./constants"
import { ownerSession } from "./owner-session"
import { postNotes } from "./post-notes"
import { report } from "./report"
import { retitle } from "./retitle"
import type { ExecuteAfter, PluginContext } from "./types"

/** After a completed shell command: bind, record the PR, rename the session, and note a merge. */
export const onExecuteAfter = async (ctx: PluginContext, deps: SessionDeps, event: ExecuteAfter): Promise<void> => {
  const command = SHELL_TOOLS.has(event.tool) && event.status === "completed" ? shellCommand(event.input) : undefined
  if (command === undefined) return
  try {
    const owner = await ownerSession(ctx, event.sessionID)
    const facts = await sessionFacts(deps.run, ctx.location.directory, owner.id)
    if (!facts) return
    const { binding, notes } = await afterCommand(command, event.result, facts, { ...deps, subagent: owner.subagent })
    if (!binding || owner.subagent) return
    await retitle(ctx, owner.id, binding, owner.title, facts.branch)
    await postNotes(ctx, owner.id, notes)
  } catch (error) {
    report(error)
  }
}
