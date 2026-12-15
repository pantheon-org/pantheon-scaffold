import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdtemp, rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import type { HandoverMeta } from "../types"
import { findOpenForSession } from "./find-open-for-session"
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

describe("findOpenForSession", () => {
  test("finds the open note of a session", async () => {
    await writeNote({ directory, meta, facts: {} })
    expect((await findOpenForSession(directory, "ses_abc"))?.meta.id).toBe(meta.id)
    expect(await findOpenForSession(directory, "ses_other")).toBeUndefined()
  })
})
