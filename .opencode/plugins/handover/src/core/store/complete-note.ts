import { readFile } from "node:fs/promises"

import type { CompletionRecord, HandoverNote } from "../types"
import { appendSection, setFrontMatter } from "../document"
import { asMeta } from "./as-meta"
import { findNoteById } from "./find-note-by-id"
import { readNote } from "./read-note"
import { writeAtomic } from "./write-atomic"

export interface CompleteInput {
  directory: string
  id: string
  record: CompletionRecord
}

/** Flip an open note to `completed`, or report that it already is. */
export const completeNote = async (
  input: CompleteInput,
): Promise<{ note: HandoverNote; changed: boolean } | undefined> => {
  const note = await findNoteById(input.directory, input.id)
  if (!note) return undefined
  if (note.meta.status === "completed") return { note, changed: false }

  const meta = {
    ...asMeta(note),
    status: "completed" as const,
    updated: input.record.at,
    completed: input.record,
  }
  let text = setFrontMatter(await readFile(note.path, "utf8"), meta)
  text = appendSection(text, "Completion", [
    `Closed ${input.record.at} by ${input.record.by}: ${input.record.summary}`,
    ...(input.record.evidence?.length ? ["", ...input.record.evidence.map((item) => `- ${item}`)] : []),
  ])
  await writeAtomic(note.path, text)
  return { note: await readNote(note.path), changed: true }
}
