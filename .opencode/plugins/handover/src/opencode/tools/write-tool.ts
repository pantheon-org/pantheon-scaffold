import type { Engine } from "../engine"
import { writeFor } from "../engine"
import type { PluginContext, ToolDefinition } from "../types"

export const writeTool = (ctx: PluginContext, engine: Engine): ToolDefinition => {
  return {
    name: "write",
    description:
      "Write or refresh this session's handover note in .context/handovers now, whatever the quota says. " +
      "The note quotes the last exchange and records the pending todos, changed files and commands run.",
    input: {
      type: "object",
      properties: { reason: { type: "string", description: "Why the note is being written, recorded in it." } },
      additionalProperties: false,
    },
    options: { namespace: "handover", codemode: true },
    execute: async (input, context) => {
      if (!context.sessionID) return { content: "No session on this tool call." }
      const session = await ctx.session.get({ sessionID: context.sessionID })
      const note = await writeFor(engine, session, undefined, "manual")
      const why = typeof input.reason === "string" && input.reason.trim() ? ` (${input.reason.trim()})` : ""
      return { content: `Handover written${why}: ${note.path}` }
    },
  }
}
