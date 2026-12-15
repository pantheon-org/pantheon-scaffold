import type { HandoverSession } from "../../core/types"
import type { PluginContext, SessionInfoLike } from "../types"
import { currentBranch } from "./current-branch"

export const sessionHeader = async (ctx: PluginContext, session: SessionInfoLike): Promise<HandoverSession> => {
  const directory = session.location?.directory ?? ctx.location.directory
  return {
    id: session.id,
    title: session.title,
    directory,
    branch: await currentBranch(ctx),
    outcome: session.outcome,
    agent: session.agent,
    model: session.model ? [session.model.providerID, session.model.id].filter(Boolean).join("/") : undefined,
    parent_id: session.parentID,
    transcript: `opencode --session ${session.id}`,
  }
}
