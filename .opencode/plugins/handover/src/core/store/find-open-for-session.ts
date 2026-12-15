import type { HandoverNote } from "../types"
import { listNotes } from "./list-notes"

export const findOpenForSession = async (
  directory: string,
  sessionID: string,
): Promise<HandoverNote | undefined> => {
  return (await listNotes(directory)).find(
    (note) => note.meta.session?.id === sessionID && note.meta.status === "open",
  )
}
