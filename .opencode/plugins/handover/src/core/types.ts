/**
 * The core types: the handover document and the notes in the store.
 *
 * Nothing here knows about OpenCode. The document is plain Markdown plus a YAML front matter a
 * person or another agent can edit by hand, so the same files can be written by one harness and
 * picked up by another.
 */

export type HandoverStatus = "open" | "completed"

export type HandoverReason = "quota" | "manual" | "command"

/** The quota window that was close to its limit when the note was written. */
export interface HandoverTrigger {
  provider: string
  window: string
  used_percent: number
  remaining_percent: number
  resets_at?: string
}

export interface HandoverSession {
  id: string
  title?: string
  directory: string
  branch?: string
  outcome?: string
  agent?: string
  model?: string
  parent_id?: string
  /** The command that reopens the session in the harness that wrote the note. */
  transcript?: string
}

export interface CompletionRecord {
  at: string
  by: string
  summary: string
  evidence?: string[]
}

export interface HandoverMeta {
  handover: 1
  id: string
  status: HandoverStatus
  created: string
  updated: string
  reason: HandoverReason
  trigger?: HandoverTrigger
  session: HandoverSession
  completed?: CompletionRecord
}

/**
 * What the note says about the work. Every field is optional because a note may be written from
 * a transcript that does not carry it; a missing field is written out as "not recorded" rather
 * than left out, so the picking-up agent can tell the difference between "nothing happened" and
 * "nobody looked".
 */
export interface HandoverFacts {
  mission?: string
  state?: string
  nextSteps?: string[]
  files?: string[]
  commands?: string[]
  questions?: string[]
}

export interface HandoverNote {
  path: string
  meta: Partial<HandoverMeta>
  body: string
  timeline: string[]
}

export interface HandoverSummary {
  id: string
  status: HandoverStatus
  created?: string
  updated?: string
  title?: string
  sessionID?: string
  reason?: string
  triggerWindow?: string
  usedPercent?: number
  path: string
}
