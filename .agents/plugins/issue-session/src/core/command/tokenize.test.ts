import { describe, expect, test } from "bun:test"

import { tokenize } from "./tokenize"

describe("tokenize", () => {
  test("splits on whitespace", () => {
    expect(tokenize("  git   switch -c  feat/1-a ")).toEqual(["git", "switch", "-c", "feat/1-a"])
  })

  test("joins quoted words and drops the quotes", () => {
    expect(tokenize(`gh pr create --title "a b" --head 'feat/2-x'`)).toEqual([
      "gh",
      "pr",
      "create",
      "--title",
      "a b",
      "--head",
      "feat/2-x",
    ])
  })

  test("keeps an escaped character", () => {
    expect(tokenize("echo a\\ b \\\"c")).toEqual(["echo", "a b", '"c'])
  })

  test("returns nothing for an empty segment", () => {
    expect(tokenize("   ")).toEqual([])
  })
})
