import type { HandoverNote, HandoverStatus, HandoverSummary } from "../types"

export const summarise = (note: HandoverNote): HandoverSummary => {
  const meta = note.meta
  return {
    id: String(meta.id ?? ""),
    status: (meta.status as HandoverStatus) ?? "open",
    created: meta.created,
    updated: meta.updated,
    title: meta.session?.title,
    sessionID: meta.session?.id,
    reason: meta.reason,
    triggerWindow: meta.trigger?.window,
    usedPercent: meta.trigger?.used_percent,
    path: note.path,
  }
}
