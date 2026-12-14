/**
 * The directory of handovers: find, read, write and close the Markdown notes.
 *
 * Every function takes the directory as an argument, so a harness only has to decide where
 * `.context/handovers` lives. Writes are atomic: a note is written to a temporary file beside it
 * and renamed into place, because a quota limit that stops the process halfway must not leave a
 * half-written note where a picking-up agent expects a whole one.
 */

import { mkdir, readFile, readdir, rename, unlink, writeFile } from "node:fs/promises"
import { join } from "node:path"

import {
  appendSection,
  handoverFileName,
  parseHandover,
  renderHandover,
  reviseMeta,
  setFrontMatter,
  type CompletionRecord,
  type HandoverFacts,
  type HandoverMeta,
  type HandoverStatus,
} from "./document.js"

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

export async function ensureHandoverDir(directory: string): Promise<void> {
  await mkdir(directory, { recursive: true })
}

/** Every readable note in the directory, oldest first, so the oldest open one is first to pick up. */
export async function listNotes(directory: string): Promise<HandoverNote[]> {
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

export async function readNote(path: string): Promise<HandoverNote> {
  const text = await readFile(path, "utf8")
  const parsed = parseHandover(text)
  return { path, meta: parsed.meta, body: parsed.body, timeline: parsed.timeline }
}

export function summarise(note: HandoverNote): HandoverSummary {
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

export async function listSummaries(directory: string, status?: HandoverStatus | "all"): Promise<HandoverSummary[]> {
  const notes = await listNotes(directory)
  return notes.map(summarise).filter((note) => !status || status === "all" || note.status === status)
}

export async function findNoteById(directory: string, id: string): Promise<HandoverNote | undefined> {
  return (await listNotes(directory)).find((note) => note.meta.id === id)
}

export async function findOpenForSession(directory: string, sessionID: string): Promise<HandoverNote | undefined> {
  return (await listNotes(directory)).find(
    (note) => note.meta.session?.id === sessionID && note.meta.status === "open",
  )
}

export interface WriteInput {
  directory: string
  meta: HandoverMeta
  facts: HandoverFacts
  timeline?: string[]
  /** The note this revision replaces; its id, creation time and file name are kept. */
  previous?: HandoverNote
}

/** Write a note, keeping the name and id of the open note it revises. */
export async function writeNote(input: WriteInput): Promise<HandoverNote> {
  await ensureHandoverDir(input.directory)
  const meta = input.previous?.meta.id
    ? reviseMeta(asMeta(input.previous), input.meta, input.meta.status)
    : input.meta
  const path = input.previous?.path ?? join(input.directory, handoverFileName(meta))
  const text = renderHandover({ meta, facts: input.facts, timeline: input.timeline })
  await writeAtomic(path, text)
  return readNote(path)
}

export interface CompleteInput {
  directory: string
  id: string
  record: CompletionRecord
}

/** Flip an open note to `completed`, or report that it already is. */
export async function completeNote(
  input: CompleteInput,
): Promise<{ note: HandoverNote; changed: boolean } | undefined> {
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

export function asMeta(note: HandoverNote): HandoverMeta {
  return note.meta as HandoverMeta
}

function sortKey(note: HandoverNote): string {
  return String(note.meta.created ?? "") + note.path
}

async function writeAtomic(path: string, text: string): Promise<void> {
  const temporary = `${path}.tmp-${process.pid}-${Math.random().toString(16).slice(2, 8)}`
  await writeFile(temporary, text, "utf8")
  try {
    await rename(temporary, path)
  } catch (error) {
    await unlink(temporary).catch(() => {})
    throw error
  }
}

function isMissing(error: unknown): boolean {
  return typeof error === "object" && error !== null && (error as { code?: string }).code === "ENOENT"
}
