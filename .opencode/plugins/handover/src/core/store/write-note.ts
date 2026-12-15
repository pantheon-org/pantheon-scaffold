import { join } from "node:path"

import type { HandoverFacts, HandoverMeta, HandoverNote } from "../types"
import { handoverFileName, renderHandover, reviseMeta } from "../document"
import { asMeta } from "./as-meta"
import { ensureHandoverDir } from "./ensure-handover-dir"
import { readNote } from "./read-note"
import { writeAtomic } from "./write-atomic"

export interface WriteInput {
  directory: string
  meta: HandoverMeta
  facts: HandoverFacts
  timeline?: string[]
  /** The note this revision replaces; its id, creation time and file name are kept. */
  previous?: HandoverNote
}

/** Write a note, keeping the name and id of the open note it revises. */
export const writeNote = async (input: WriteInput): Promise<HandoverNote> => {
  await ensureHandoverDir(input.directory)
  const meta = input.previous?.meta.id ? reviseMeta(asMeta(input.previous), input.meta, input.meta.status) : input.meta
  const path = input.previous?.path ?? join(input.directory, handoverFileName(meta))
  const text = renderHandover({ meta, facts: input.facts, timeline: input.timeline })
  await writeAtomic(path, text)
  return readNote(path)
}
