import { afterEach, describe, expect, test } from "bun:test"
import { homedir } from "node:os"
import { join } from "node:path"

import { quotaSnapshotPath } from "./quota-snapshot-path"

const original = process.env.XDG_STATE_HOME

afterEach(() => {
  if (original === undefined) delete process.env.XDG_STATE_HOME
  else process.env.XDG_STATE_HOME = original
})

describe("quotaSnapshotPath", () => {
  test("prefers XDG_STATE_HOME when it is set", () => {
    process.env.XDG_STATE_HOME = "/state"
    expect(quotaSnapshotPath()).toBe(join("/state", "opencode", "opencode-quota", "snapshot-v6.json"))
  })

  test("falls back to ~/.local/state", () => {
    delete process.env.XDG_STATE_HOME
    expect(quotaSnapshotPath()).toBe(join(homedir(), ".local", "state", "opencode", "opencode-quota", "snapshot-v6.json"))
  })
})
