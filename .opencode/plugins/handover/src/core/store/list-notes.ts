import { readdir } from "node:fs/promises"
import { join } from "node:path"

import type { HandoverNote } from "../types"
import { isMissing } from "./is-missing"
import { readNote } from "./read-note"
import { sortKey } from "./sort-key"

/** Every readable note in the directory, oldest first, so the oldest open one is first to pick up. */
export const listNotes = async (directory: string): Promise<HandoverNote[]> => {
  let entries: string[]
  try {
    entries = await readdir(directory)
  } catch (error) {
    if (isMissing(error)) return []
    throw error
  }
  const notes: HandoverNote[] = []
  for (const entry of entries) {
    if (!entry.endsWith(".md")) continue
    const path = join(directory, entry)
    try {
      notes.push(await readNote(path))
    } catch {
      // A note another process is mid-write on, or a file that is not a handover: skip it.
    }
  }
  return notes.sort((left, right) => sortKey(left).localeCompare(sortKey(right)))
}
