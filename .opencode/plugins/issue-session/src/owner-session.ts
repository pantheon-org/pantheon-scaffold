import type { PluginContext } from "./types"

/**
 * The session whose binding applies: a subagent's child session is held to its parent's issue.
 * `subagent` says the call came from a child, which never binds or renames.
 */
export const ownerSession = async (
  ctx: PluginContext,
  sessionID: string,
): Promise<{ id: string; subagent: boolean; title: string | undefined }> => {
  const info = await ctx.session.get({ sessionID })
  if (info.parentID) return { id: info.parentID, subagent: true, title: undefined }
  return { id: sessionID, subagent: false, title: info.title }
}
