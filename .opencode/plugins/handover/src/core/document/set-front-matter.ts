import type { HandoverMeta } from "../types"
import { FRONT_MATTER } from "./constants"
import { renderFrontMatter } from "./render-front-matter"

/** Replace a note's front matter and keep its body, for a close that must not rewrite the record. */
export const setFrontMatter = (text: string, meta: HandoverMeta): string => {
  const match = text.match(FRONT_MATTER)
  const body = match ? text.slice(match[0].length) : text
  return `${renderFrontMatter(meta)}\n${body.replace(/^\n+/, "")}`
}
