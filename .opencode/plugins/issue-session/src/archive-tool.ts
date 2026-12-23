import { checkArchive } from "../../../../.agents/plugins/issue-session/src/core/session/check-archive"
import { sessionFacts } from "../../../../.agents/plugins/issue-session/src/core/session/session-facts"
import type { SessionDeps } from "../../../../.agents/plugins/issue-session/src/core/types"
import { ARCHIVE_TOOL_NAME } from "./constants"
import type { PluginContext, ToolDefinition } from "./types"

/**
 * `issue_session_archive`: archives this session once the gate lets it go. It fails closed: any
 * error leaves the session as it is and says why.
 */
export const archiveTool = (ctx: PluginContext, deps: SessionDeps): ToolDefinition => ({
  name: ARCHIVE_TOOL_NAME,
  description:
    "Archive this session once its pull request has merged and no follow-up issue is left to file. " +
    "Refuses, with the reasons, while there is uncommitted, unpushed or .context/ work.",
  input: { type: "object", properties: {}, additionalProperties: false },
  execute: async (_input, context) => {
    const sessionID = context.sessionID
    if (sessionID === undefined) return { content: "issue-session: no session to archive." }
    try {
      const facts = await sessionFacts(deps.run, ctx.location.directory, sessionID)
      if (!facts) return { content: "issue-session: not a git repository; nothing archived." }
      const verdict = await checkArchive(facts, deps)
      if (!verdict.allow) return { content: verdict.reason }
      await ctx.session.update({ sessionID, archived: true })
      return { content: "issue-session: the session is archived." }
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error)
      return { content: `issue-session: the archive gate failed (${message}); nothing archived.` }
    }
  },
})
