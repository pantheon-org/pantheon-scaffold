import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import { DEFAULT_COMMIT_TYPES } from "../constants"
import { readCommitTypes } from "./read-commit-types"

let dir = ""
beforeEach(async () => {
  dir = await mkdtemp(join(tmpdir(), "issue-session-"))
})
afterEach(async () => {
  await rm(dir, { recursive: true, force: true })
})

describe("readCommitTypes", () => {
  test("reads .github/commit-types.txt in the worktree", async () => {
    await mkdir(join(dir, ".github"))
    await writeFile(join(dir, ".github", "commit-types.txt"), "# x\nfeat\nwip\n")
    expect(await readCommitTypes(dir)).toEqual(["feat", "wip"])
  })

  test("falls back to the default types when the file is missing or empty", async () => {
    expect(await readCommitTypes(dir)).toEqual([...DEFAULT_COMMIT_TYPES])
    await mkdir(join(dir, ".github"))
    await writeFile(join(dir, ".github", "commit-types.txt"), "# only comments\n")
    expect(await readCommitTypes(dir)).toEqual([...DEFAULT_COMMIT_TYPES])
  })
})
