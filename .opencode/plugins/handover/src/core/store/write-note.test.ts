import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdtemp, readdir, rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import type { HandoverMeta } from "../types"
import { handoverFileName } from "../document"
import { readNote } from "./read-note"
import { writeNote } from "./write-note"

let directory: string

beforeEach(async () => {
  directory = await mkdtemp(join(tmpdir(), "handover-store-"))
})

afterEach(async () => {
  await rm(directory, { recursive: true, force: true })
})

const meta = (id = "ho-20261214T025300Z-a1b2c3"): HandoverMeta => ({
  handover: 1,
  id,
  status: "open",
  created: "2026-12-14T02:53:00.000Z",
  updated: "2026-12-14T02:53:00.000Z",
  reason: "quota",
  session: { id: "ses_abc", title: "Fix the doctor verdict", directory: "/repo", branch: "main" },
})

describe("writeNote", () => {
  test("writes a note under the readable file name", async () => {
    const note = await writeNote({ directory, meta: meta(), facts: { mission: "Do the thing" } })
    expect(note.path).toBe(join(directory, handoverFileName(meta())))
    expect(await readdir(directory)).toEqual([handoverFileName(meta())])
    expect((await readNote(note.path)).meta.session?.title).toBe("Fix the doctor verdict")
  })

  test("keeps the id, the creation time and the file when it revises an open note", async () => {
    const first = await writeNote({ directory, meta: meta(), facts: { mission: "First" } })
    const next: HandoverMeta = {
      ...meta("ho-ignored"),
      created: "2026-12-14T03:30:00.000Z",
      updated: "2026-12-14T03:30:00.000Z",
    }
    const second = await writeNote({
      directory,
      meta: next,
      facts: { mission: "Second" },
      timeline: ["2026-12-14T03:30:00.000Z refreshed"],
      previous: first,
    })

    expect(second.path).toBe(first.path)
    expect(second.meta.id).toBe(meta().id)
    expect(second.meta.created).toBe(meta().created)
    expect(second.meta.updated).toBe("2026-12-14T03:30:00.000Z")
    expect(await readdir(directory)).toHaveLength(1)
  })
})
