import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdtemp, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import { listNotes } from "./list-notes"

let directory: string

beforeEach(async () => {
  directory = await mkdtemp(join(tmpdir(), "handover-list-"))
})

afterEach(async () => {
  await rm(directory, { recursive: true, force: true })
})

describe("listNotes", () => {
  test("throws when the directory cannot be read for a reason other than missing", async () => {
    const file = join(directory, "file")
    await writeFile(file, "not a directory")
    await expect(listNotes(file)).rejects.toThrow()
  })
})
