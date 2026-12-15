import { listSummaries } from "../../core/store"
import type { ToolDefinition } from "../types"

export const listTool = (directory: string): ToolDefinition => {
  return {
    name: "list",
    description: "List the handover notes in .context/handovers, open ones by default.",
    input: {
      type: "object",
      properties: { status: { type: "string", enum: ["open", "completed", "all"] } },
      additionalProperties: false,
    },
    options: { namespace: "handover", codemode: true },
    execute: async (input) => {
      const status = input.status === "completed" || input.status === "all" ? input.status : "open"
      const notes = await listSummaries(directory, status)
      if (!notes.length) return { content: `No ${status === "all" ? "" : `${status} `}handovers in ${directory}.` }
      const lines = notes.map(
        (note) =>
          `- ${note.id} · ${note.status} · ${note.created ?? "no date"} · ${note.title ?? "(untitled)"} · ${note.path}`,
      )
      return { content: `${notes.length} handover(s):\n${lines.join("\n")}` }
    },
  }
}
