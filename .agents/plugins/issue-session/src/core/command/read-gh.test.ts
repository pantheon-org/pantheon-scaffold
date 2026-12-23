import { describe, expect, test } from "bun:test"

import { readGh } from "./read-gh"

const words = (text: string) => text.split(" ")

describe("readGh", () => {
  test("reads gh pr create, with and without --head", () => {
    expect(readGh(words("gh pr create --fill"))).toEqual({ kind: "pr-create" })
    expect(readGh(words("gh pr create --head feat/2-x --fill"))).toEqual({ kind: "pr-create", head: "feat/2-x" })
    expect(readGh(words("gh pr create -H feat/2-x"))).toEqual({ kind: "pr-create", head: "feat/2-x" })
    expect(readGh(words("gh pr create --head=feat/2-x"))).toEqual({ kind: "pr-create", head: "feat/2-x" })
  })

  test("reads gh pr merge and its number", () => {
    expect(readGh(words("gh pr merge 12 --squash"))).toEqual({ kind: "pr-merge", pr: 12 })
    expect(readGh(words("gh pr merge https://github.com/o/r/pull/34"))).toEqual({ kind: "pr-merge", pr: 34 })
    expect(readGh(words("gh pr merge --auto"))).toEqual({ kind: "pr-merge" })
  })

  test("returns nothing for other gh commands", () => {
    expect(readGh(words("gh pr view 12"))).toBeUndefined()
    expect(readGh(words("gh issue create"))).toBeUndefined()
    expect(readGh(["gh"])).toBeUndefined()
    expect(readGh(words("git status"))).toBeUndefined()
  })
})
