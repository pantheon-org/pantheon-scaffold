import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdtemp, rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import type { HandoverMeta } from "../../core/types"
import { writeNote } from "../../core/store"
import { completeTool } from "./complete-tool"

let directory: string

beforeEach(async () => {
  directory = await mkdtemp(join(tmpdir(), "handover-tool-"))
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
  session: { id: "ses_abc", title: "Fix the doctor verdict", directory: "/repo" },
}

describe("completeTool", () => {
  test("requires both the id and the summary", async () => {
    const result = await completeTool(directory).execute({ id: "", summary: "" }, {})
    expect(result.content).toBe("Both `id` and `summary` are required.")
  })

  test("reports an unknown id", async () => {
    const result = await completeTool(directory).execute({ id: "ho-missing", summary: "done" }, {})
    expect(result.content).toContain("No handover with id ho-missing")
  })

  test("closes an open note and is idempotent", async () => {
    await writeNote({ directory, meta, facts: {} })
    const tool = completeTool(directory)
    const first = await tool.execute({ id: meta.id, summary: "done", evidence: ["cargo test"] }, { agent: "build" })
    expect(first.content).toContain(`Closed ${meta.id}`)
    const again = await tool.execute({ id: meta.id, summary: "again" }, {})
    expect(again.content).toContain("already completed")
  })
})
