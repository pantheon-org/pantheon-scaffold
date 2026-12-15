import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import { DEFAULT_OPTIONS } from "../config"
import { readSnapshotFile } from "./read-snapshot-file"

let stateHome: string
const original = process.env.XDG_STATE_HOME
const now = Date.parse("2026-12-14T02:53:00.000Z")

beforeEach(async () => {
  stateHome = await mkdtemp(join(tmpdir(), "handover-snapshot-"))
  process.env.XDG_STATE_HOME = stateHome
  await mkdir(join(stateHome, "opencode", "opencode-quota"), { recursive: true })
})

afterEach(async () => {
  if (original === undefined) delete process.env.XDG_STATE_HOME
  else process.env.XDG_STATE_HOME = original
  await rm(stateHome, { recursive: true, force: true })
})

describe("readSnapshotFile", () => {
  test("reads the snapshot file from the state directory", async () => {
    const payload = {
      entries: {
        a: {
          providerId: "opencode-go",
          okAtMs: now,
          rows: [{ row: { type: "quota", window: "five_hour", percentRemaining: 8 } }],
        },
      },
    }
    await writeFile(join(stateHome, "opencode", "opencode-quota", "snapshot-v6.json"), JSON.stringify(payload))
    const reading = await readSnapshotFile(DEFAULT_OPTIONS, now)
    expect(reading?.source).toBe("file")
    expect(reading?.windows[0].used_percent).toBe(92)
  })

  test("returns undefined when the snapshot is unreadable", async () => {
    await writeFile(join(stateHome, "opencode", "opencode-quota", "snapshot-v6.json"), "{")
    expect(await readSnapshotFile(DEFAULT_OPTIONS, now)).toBeUndefined()
  })
})
