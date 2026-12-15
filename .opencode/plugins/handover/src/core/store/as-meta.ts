import type { HandoverMeta, HandoverNote } from "../types"

export const asMeta = (note: HandoverNote): HandoverMeta => {
  return note.meta as HandoverMeta
}
