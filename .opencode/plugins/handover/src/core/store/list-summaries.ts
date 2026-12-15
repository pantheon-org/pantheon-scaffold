import type { HandoverStatus, HandoverSummary } from "../types"
import { listNotes } from "./list-notes"
import { summarise } from "./summarise"

export const listSummaries = async (
  directory: string,
  status?: HandoverStatus | "all",
): Promise<HandoverSummary[]> => {
  const notes = await listNotes(directory)
  return notes.map(summarise).filter((note) => !status || status === "all" || note.status === status)
}
