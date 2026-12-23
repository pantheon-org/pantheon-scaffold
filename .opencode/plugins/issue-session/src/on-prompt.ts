import { atBoundary } from "../../../../.agents/plugins/issue-session/src/core/session/at-boundary"
import { sessionFacts } from "../../../../.agents/plugins/issue-session/src/core/session/session-facts"
import type { SessionDeps } from "../../../../.agents/plugins/issue-session/src/core/types"
import { ownerSession } from "./owner-session"
import { postNotes } from "./post-notes"
import { report } from "./report"
import type { PluginContext, PromptEvent } from "./types"

/** At each prompt: bind if needed, bring the PR up to date, rename a drifted title, and note a merge. */
export const onPrompt = async (ctx: PluginContext, deps: SessionDeps, event: PromptEvent): Promise<void> => {
  try {
    const owner = await ownerSession(ctx, event.sessionID)
    if (owner.subagent) return
    const facts = await sessionFacts(deps.run, ctx.location.directory, owner.id)
    if (!facts) return
    const { binding, notes, title } = await atBoundary(owner.title ?? "", facts, deps)
    if (!binding) return
    if (title !== undefined) await ctx.session.update({ sessionID: owner.id, title })
    await postNotes(ctx, owner.id, notes)
  } catch (error) {
    report(error)
  }
}
