import type { HandoverMeta } from "../types"
import { COMPLETION, FRONT_MATTER, TIMELINE } from "./constants"
import { parseYaml } from "./parse-yaml"

export interface ParsedHandover {
  meta: Partial<HandoverMeta>
  body: string
  /** The lines under `## Timeline`, without the heading. */
  timeline: string[]
  /** The whole section after `## Completion`, when the note is closed. */
  completion?: string
}

/** Read a note back: the front matter, the body and the timeline the writer must preserve. */
export const parseHandover = (text: string): ParsedHandover => {
  const match = text.match(FRONT_MATTER)
  const meta = match ? (parseYaml(match[1]) as Partial<HandoverMeta>) : {}
  const body = match ? text.slice(match[0].length) : text
  const timelineBlock = body.match(TIMELINE)
  const completionBlock = body.match(COMPLETION)
  const timeline = timelineBlock
    ? timelineBlock[1]
        .split(/\r?\n/)
        .map((line) => line.replace(/^\s*-\s?/, "").trim())
        .filter(Boolean)
    : []
  return { meta, body, timeline, completion: completionBlock?.[1]?.trim() }
}
