import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdtemp, readdir, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import { readBinding } from "./read-binding"
import { writeBinding } from "./write-binding"

let dir = ""
beforeEach(async () => {
  dir = await mkdtemp(join(tmpdir(), "issue-session-"))
})
afterEach(async () => {
  await rm(dir, { recursive: true, force: true })
})

describe("the binding store", () => {
  test("writes and reads back a record", async () => {
    const path = join(dir, "issue-sessions", "s.json")
    await writeBinding(path, { issue: 5, source: "branch", blockers: [], titleOptOut: false })
    expect(await readBinding(path)).toEqual({ issue: 5, source: "branch", blockers: [], titleOptOut: false })
    expect(await readdir(join(dir, "issue-sessions"))).toEqual(["s.json"])
  })

  test("reads a missing, unreadable or malformed record as none", async () => {
    expect(await readBinding(join(dir, "none.json"))).toBeUndefined()
    await writeFile(join(dir, "bad.json"), "{not json")
    expect(await readBinding(join(dir, "bad.json"))).toBeUndefined()
    await writeFile(join(dir, "wrong.json"), '{"issue":"x"}')
    expect(await readBinding(join(dir, "wrong.json"))).toBeUndefined()
  })
})
