import type { HandoverNote } from "../types"

export const sortKey = (note: HandoverNote): string => {
  return String(note.meta.created ?? "") + note.path
}
