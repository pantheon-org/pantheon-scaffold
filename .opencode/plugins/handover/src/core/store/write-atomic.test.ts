import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdtemp, readFile, readdir, rm, mkdir } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import { writeAtomic } from "./write-atomic"

let directory: string

beforeEach(async () => {
  directory = await mkdtemp(join(tmpdir(), "handover-atomic-"))
})

afterEach(async () => {
  await rm(directory, { recursive: true, force: true })
})

describe("writeAtomic", () => {
  test("writes the file and leaves no temporary behind", async () => {
    const path = join(directory, "note.md")
    await writeAtomic(path, "hello")
    expect(await readFile(path, "utf8")).toBe("hello")
    expect(await readdir(directory)).toEqual(["note.md"])
  })

  test("cleans up the temporary when the rename fails", async () => {
    const path = join(directory, "target")
    await mkdir(path)
    await expect(writeAtomic(path, "hello")).rejects.toThrow()
    expect(await readdir(directory)).toEqual(["target"])
  })
})
