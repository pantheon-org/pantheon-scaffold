import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdtemp, rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import type { HandoverMeta } from "../types"
import { completeNote } from "./complete-note"
import { findNoteById } from "./find-note-by-id"
import { readNote } from "./read-note"
import { writeNote } from "./write-note"

let directory: string

beforeEach(async () => {
  directory = await mkdtemp(join(tmpdir(), "handover-store-"))
})

afterEach(async () => {
  await rm(directory, { recursive: true, force: true })
})

const meta: HandoverMeta = {
  handover: 1,
  id: "ho-20261214T025300Z-a1b2c3",
  status: "open",
  created: "2026-12-14T02:53:00.000Z",
  updated: "2026-12-14T02:53:00.000Z",
  reason: "quota",
  session: { id: "ses_abc", title: "Fix the doctor verdict", directory: "/repo", branch: "main" },
}

describe("completeNote", () => {
  test("flips the status and records who closed it and why", async () => {
    await writeNote({ directory, meta, facts: { mission: "Do the thing", nextSteps: ["Finish"] } })
    const result = await completeNote({
      directory,
      id: meta.id,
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
    await writeNote({ directory, meta, facts: {} })
    const record = { at: "2026-12-14T04:00:00.000Z", by: "agent:build", summary: "done" }
    await completeNote({ directory, id: meta.id, record })
    const again = await completeNote({ directory, id: meta.id, record: { ...record, summary: "different" } })

    expect(again?.changed).toBe(false)
    expect((await readNote((await findNoteById(directory, meta.id))!.path)).meta.completed?.summary).toBe("done")
  })

  test("reports an id it cannot find", async () => {
    expect(await completeNote({ directory, id: "ho-missing", record: { at: "x", by: "y", summary: "z" } })).toBeUndefined()
  })
})
