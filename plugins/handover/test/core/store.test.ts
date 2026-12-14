import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdtemp, readdir, rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import { handoverFileName, type HandoverMeta } from "../../src/core/document.js"
import {
  completeNote,
  findNoteById,
  findOpenForSession,
  listSummaries,
  readNote,
  writeNote,
} from "../../src/core/store.js"

let directory: string

beforeEach(async () => {
  directory = await mkdtemp(join(tmpdir(), "handover-store-"))
})

afterEach(async () => {
  await rm(directory, { recursive: true, force: true })
})

function meta(id = "ho-20261214T025300Z-a1b2c3"): HandoverMeta {
  return {
    handover: 1,
    id,
    status: "open",
    created: "2026-12-14T02:53:00.000Z",
    updated: "2026-12-14T02:53:00.000Z",
    reason: "quota",
    session: { id: "ses_abc", title: "Fix the doctor verdict", directory: "/repo", branch: "main" },
  }
}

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

describe("finding and listing", () => {
  test("finds the open note of a session", async () => {
    await writeNote({ directory, meta: meta(), facts: {} })
    expect((await findOpenForSession(directory, "ses_abc"))?.meta.id).toBe(meta().id)
    expect(await findOpenForSession(directory, "ses_other")).toBeUndefined()
  })

  test("lists open and completed notes apart", async () => {
    const open = await writeNote({ directory, meta: meta(), facts: {} })
    const closed = await writeNote({
      directory,
      meta: { ...meta("ho-20261213T010000Z-ffffff"), created: "2026-12-13T01:00:00.000Z" },
      facts: {},
    })
    await completeNote({
      directory,
      id: String(closed.meta.id),
      record: { at: "2026-12-13T02:00:00.000Z", by: "agent:build", summary: "done" },
    })

    expect((await listSummaries(directory, "open")).map((note) => note.id)).toEqual([String(open.meta.id)])
    expect((await listSummaries(directory, "completed")).map((note) => note.id)).toEqual([String(closed.meta.id)])
    expect(await listSummaries(directory, "all")).toHaveLength(2)
  })

  test("returns nothing for a directory that does not exist yet", async () => {
    expect(await listSummaries(join(directory, "missing"))).toEqual([])
  })
})

describe("completeNote", () => {
  test("flips the status and records who closed it and why", async () => {
    await writeNote({ directory, meta: meta(), facts: { mission: "Do the thing", nextSteps: ["Finish"] } })
    const result = await completeNote({
      directory,
      id: meta().id,
      record: {
        at: "2026-12-14T04:00:00.000Z",
        by: "agent:build",
        summary: "Finished the step",
        evidence: ["cargo test -p scaffold-core"],
      },
    })

    expect(result?.changed).toBe(true)
    expect(result?.note.meta.status).toBe("completed")
    expect(result?.note.meta.completed?.by).toBe("agent:build")
    expect(result?.note.body).toContain("## Completion")
    expect(result?.note.body).toContain("cargo test -p scaffold-core")
    expect(result?.note.meta.updated).toBe("2026-12-14T04:00:00.000Z")
  })

  test("is idempotent: a closed note is not reopened or rewritten", async () => {
    await writeNote({ directory, meta: meta(), facts: {} })
    const record = { at: "2026-12-14T04:00:00.000Z", by: "agent:build", summary: "done" }
    await completeNote({ directory, id: meta().id, record })
    const again = await completeNote({ directory, id: meta().id, record: { ...record, summary: "different" } })

    expect(again?.changed).toBe(false)
    expect((await readNote((await findNoteById(directory, meta().id))!.path)).meta.completed?.summary).toBe("done")
  })

  test("reports an id it cannot find", async () => {
    expect(await completeNote({ directory, id: "ho-missing", record: { at: "x", by: "y", summary: "z" } })).toBeUndefined()
  })
})
