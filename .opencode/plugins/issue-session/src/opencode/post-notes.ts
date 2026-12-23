import type { PluginContext } from "./types"

/** Tells the agent about a merge; the other notes are covered by renaming the session directly. */
export const postNotes = async (ctx: PluginContext, sessionID: string, notes: readonly string[]): Promise<void> => {
  for (const text of notes.filter((note) => note.includes("is merged"))) await ctx.session.synthetic({ sessionID, text })
}
