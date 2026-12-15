import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import type { HandoverMeta } from "../types"
import { completeNote } from "./complete-note"
import { listSummaries } from "./list-summaries"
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

describe("listSummaries", () => {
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

  test("skips files that are not notes and notes it cannot read", async () => {
    await writeNote({ directory, meta: meta(), facts: {} })
    await writeFile(join(directory, "notes.txt"), "not a note")
    await mkdir(join(directory, "unreadable.md"))
    const summaries = await listSummaries(directory)
    expect(summaries).toHaveLength(1)
    expect(summaries[0].status).toBe("open")
  })
})
