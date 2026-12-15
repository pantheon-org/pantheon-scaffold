import { completeNote } from "../../core/store"
import type { ToolDefinition } from "../types"

export const completeTool = (directory: string): ToolDefinition => {
  return {
    name: "complete",
    description:
      "Close a handover note by flipping its status from open to completed. Only call it once every " +
      "next step is done or dropped with a reason, and say what finished it.",
    input: {
      type: "object",
      properties: {
        id: { type: "string", description: "The handover id, as written in its front matter." },
        summary: { type: "string", description: "What finished the work, in one sentence." },
        evidence: {
          type: "array",
          items: { type: "string" },
          description: "Commands, pull requests or paths that show it is done.",
        },
      },
      required: ["id", "summary"],
      additionalProperties: false,
    },
    options: { namespace: "handover", codemode: true },
    execute: async (input, context) => {
      const id = typeof input.id === "string" ? input.id.trim() : ""
      const summary = typeof input.summary === "string" ? input.summary.trim() : ""
      if (!id || !summary) return { content: "Both `id` and `summary` are required." }
      const evidence = Array.isArray(input.evidence) ? input.evidence.map(String) : undefined
      const result = await completeNote({
        directory,
        id,
        record: {
          at: new Date().toISOString(),
          by: context.agent ? `agent:${context.agent}` : "agent",
          summary,
          evidence,
        },
      })
      if (!result) return { content: `No handover with id ${id} in ${directory}.` }
      if (!result.changed) return { content: `${id} was already completed; nothing changed.` }
      return { content: `Closed ${id}: ${result.note.path}` }
    },
  }
}
