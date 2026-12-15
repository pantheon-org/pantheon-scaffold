import { readFile } from "node:fs/promises"

import type { HandoverNote } from "../types"
import { parseHandover } from "../document"

export const readNote = async (path: string): Promise<HandoverNote> => {
  const text = await readFile(path, "utf8")
  const parsed = parseHandover(text)
  return { path, meta: parsed.meta, body: parsed.body, timeline: parsed.timeline }
}
