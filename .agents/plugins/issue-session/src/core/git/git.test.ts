import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import { commonDir } from "./common-dir"
import { contextFiles } from "./context-files"
import { currentBranch } from "./current-branch"
import { fakeRun } from "./fake-run"
import { isDirty } from "./is-dirty"
import { hasUpstream } from "./has-upstream"
import { headCommit } from "./head-commit"
import { notOnRemotes } from "./not-on-remotes"

const ok = (stdout: string) => ({ code: 0, stdout })

describe("git reads", () => {
  test("currentBranch reads the checked-out branch, or none when detached or failing", async () => {
    expect(await currentBranch(fakeRun({ "git branch --show-current": ok("feat/1-a\n") }), "/w")).toBe("feat/1-a")
    expect(await currentBranch(fakeRun({ "git branch --show-current": ok("\n") }), "/w")).toBeUndefined()
    expect(await currentBranch(fakeRun({}), "/w")).toBeUndefined()
  })

  test("commonDir reads the absolute common directory", async () => {
    const run = fakeRun({ "git rev-parse --path-format=absolute --git-common-dir": ok("/repo/.git\n") })
    expect(await commonDir(run, "/w")).toBe("/repo/.git")
    expect(run.calls[0]?.options.cwd).toBe("/w")
    expect(await commonDir(fakeRun({}), "/w")).toBeUndefined()
  })

  test("isDirty reports uncommitted changes, or undefined when git fails", async () => {
    expect(await isDirty(fakeRun({ "git status --porcelain": ok(" M a\n") }), "/w")).toBe(true)
    expect(await isDirty(fakeRun({ "git status --porcelain": ok("") }), "/w")).toBe(false)
    expect(await isDirty(fakeRun({}), "/w")).toBeUndefined()
  })

  test("hasUpstream says whether the branch tracks a remote branch", async () => {
    const run = fakeRun({ "git rev-parse --abbrev-ref --symbolic-full-name @{upstream}": ok("origin/x\n") })
    expect(await hasUpstream(run, "/w")).toBe(true)
    expect(await hasUpstream(fakeRun({}), "/w")).toBe(false)
  })

  test("headCommit reads HEAD, or none when git fails", async () => {
    expect(await headCommit(fakeRun({ "git rev-parse HEAD": ok("abc\n") }), "/w")).toBe("abc")
    expect(await headCommit(fakeRun({}), "/w")).toBeUndefined()
  })

  test("notOnRemotes counts commits on no remote branch, or undefined when git fails", async () => {
    expect(await notOnRemotes(fakeRun({ "git rev-list --count HEAD --not --remotes": ok("3\n") }), "/w")).toBe(3)
    expect(await notOnRemotes(fakeRun({ "git rev-list --count HEAD --not --remotes": ok("") }), "/w")).toBeUndefined()
    expect(await notOnRemotes(fakeRun({}), "/w")).toBeUndefined()
  })
})

describe("contextFiles", () => {
  let dir = ""
  beforeEach(async () => {
    dir = await mkdtemp(join(tmpdir(), "issue-session-"))
  })
  afterEach(async () => {
    await rm(dir, { recursive: true, force: true })
  })

  test("lists every file under .context, sorted, relative to the worktree", async () => {
    await mkdir(join(dir, ".context", "plans"), { recursive: true })
    await writeFile(join(dir, ".context", "plans", "b.md"), "")
    await writeFile(join(dir, ".context", "a.md"), "")
    expect(await contextFiles(dir)).toEqual([".context/a.md", ".context/plans/b.md"])
  })

  test("lists nothing when there is no .context", async () => {
    expect(await contextFiles(dir)).toEqual([])
  })
})
