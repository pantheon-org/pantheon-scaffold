import { describe, expect, test } from "bun:test"

import { readGit } from "./read-git"

const words = (text: string) => text.split(" ")

describe("readGit", () => {
  test("reads a new branch from git switch", () => {
    expect(readGit(words("git switch -c feat/2-x"))).toEqual({ kind: "branch", verb: "create", branch: "feat/2-x" })
    expect(readGit(words("git switch -C feat/2-x origin/main"))).toEqual({
      kind: "branch",
      verb: "create",
      branch: "feat/2-x",
    })
    expect(readGit(words("git switch --create feat/2-x"))).toEqual({
      kind: "branch",
      verb: "create",
      branch: "feat/2-x",
    })
    expect(readGit(words("git switch --create=feat/2-x"))).toEqual({
      kind: "branch",
      verb: "create",
      branch: "feat/2-x",
    })
  })

  test("reads a new branch from git checkout -b and -B", () => {
    expect(readGit(words("git checkout -b fix/3-y origin/main"))).toEqual({
      kind: "branch",
      verb: "create",
      branch: "fix/3-y",
    })
    expect(readGit(words("git checkout -B fix/3-y"))).toEqual({ kind: "branch", verb: "create", branch: "fix/3-y" })
  })

  test("reads the new name from git branch -m", () => {
    expect(readGit(words("git branch -m feat/4-z"))).toEqual({ kind: "branch", verb: "rename", branch: "feat/4-z" })
    expect(readGit(words("git branch -M old feat/4-z"))).toEqual({ kind: "branch", verb: "rename", branch: "feat/4-z" })
    expect(readGit(words("git branch --move old feat/4-z"))).toEqual({
      kind: "branch",
      verb: "rename",
      branch: "feat/4-z",
    })
  })

  test("reads the branch of git worktree add -b", () => {
    expect(readGit(words("git worktree add -b feat/5-w ../w origin/main"))).toEqual({
      kind: "branch",
      verb: "worktree",
      branch: "feat/5-w",
    })
  })

  test("keeps the directory of git -C and skips the other global options", () => {
    expect(readGit(words("git -C /tmp/x -c a=b --no-pager switch -c feat/6-v"))).toEqual({
      kind: "branch",
      verb: "create",
      branch: "feat/6-v",
      dir: "/tmp/x",
    })
  })

  test("returns nothing for a command that makes no branch", () => {
    expect(readGit(words("git switch main"))).toBeUndefined()
    expect(readGit(words("git checkout feat/2-x"))).toBeUndefined()
    expect(readGit(words("git branch -d old"))).toBeUndefined()
    expect(readGit(words("git branch -m"))).toBeUndefined()
    expect(readGit(words("git switch -c"))).toBeUndefined()
    expect(readGit(words("git worktree list"))).toBeUndefined()
    expect(readGit(words("git worktree add ../w"))).toBeUndefined()
    expect(readGit(words("git status"))).toBeUndefined()
    expect(readGit(["git"])).toBeUndefined()
    expect(readGit(words("git -C"))).toBeUndefined()
    expect(readGit(words("ls -la"))).toBeUndefined()
  })
})
