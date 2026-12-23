import { atBoundary } from "../../../../.agents/plugins/issue-session/src/core/session/at-boundary"
import { sessionFacts } from "../../../../.agents/plugins/issue-session/src/core/session/session-facts"
import type { SessionDeps } from "../../../../.agents/plugins/issue-session/src/core/types"
import { ownerSession } from "./owner-session"
import { report } from "./report"
import type { PluginContext, TitleRequest } from "./types"

/** Names a bound session `#N <slug>` instead of asking the model for a title. */
export const onTitle = async (ctx: PluginContext, deps: SessionDeps, event: TitleRequest): Promise<void> => {
  try {
    const owner = await ownerSession(ctx, event.sessionID)
    if (owner.subagent) return
    const facts = await sessionFacts(deps.run, ctx.location.directory, owner.id)
    if (!facts) return
    const { title } = await atBoundary("", facts, deps)
    if (title !== undefined) event.result = title
  } catch (error) {
    report(error)
  }
}
