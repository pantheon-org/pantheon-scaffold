import type { MessageLike, PluginContext } from "../types"

export const readMessages = async (ctx: PluginContext, sessionID: string): Promise<MessageLike[]> => {
  try {
    return (await ctx.session.context({ sessionID })) ?? []
  } catch {
    return []
  }
}
