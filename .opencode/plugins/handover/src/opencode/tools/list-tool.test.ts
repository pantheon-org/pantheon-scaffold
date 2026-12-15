import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdtemp, rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import type { HandoverMeta } from "../../core/types"
import { writeNote } from "../../core/store"
import { listTool } from "./list-tool"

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

describe("listTool", () => {
  test("says when there are no notes", async () => {
    const result = await listTool(directory).execute({}, {})
    expect(result.content).toBe(`No open handovers in ${directory}.`)
  })

  test("lists the notes and answers the all filter", async () => {
    await writeNote({ directory, meta, facts: {} })
    const result = await listTool(directory).execute({}, {})
    expect(result.content).toContain("1 handover(s)")
    expect(result.content).toContain(meta.id)
    const all = await listTool(directory).execute({ status: "all" }, {})
    expect(all.content).toContain("1 handover(s)")
  })

  test("uses the completed filter", async () => {
    const result = await listTool(directory).execute({ status: "completed" }, {})
    expect(result.content).toBe(`No completed handovers in ${directory}.`)
  })
})
