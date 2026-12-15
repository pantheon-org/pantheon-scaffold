import type { HandoverMeta, HandoverStatus } from "../types"

/**
 * Build the next revision's meta from the note it replaces: the id, the creation time and the
 * reason survive, and the status is reopened only by an explicit close.
 */
export const reviseMeta = (
  previous: HandoverMeta,
  next: Omit<HandoverMeta, "handover" | "id" | "created" | "status">,
  status: HandoverStatus = "open",
): HandoverMeta => {
  return {
    ...next,
    handover: 1,
    id: previous.id,
    created: previous.created,
    status,
  }
}
