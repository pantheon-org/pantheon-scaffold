import type { HandoverNote } from "../types"
import { listNotes } from "./list-notes"

export const findNoteById = async (directory: string, id: string): Promise<HandoverNote | undefined> => {
  return (await listNotes(directory)).find((note) => note.meta.id === id)
}
