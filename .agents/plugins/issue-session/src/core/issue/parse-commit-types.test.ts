import { describe, expect, test } from "bun:test"

import { parseCommitTypes } from "./parse-commit-types"

describe("parseCommitTypes", () => {
  test("keeps one type per line and drops comments and blank lines", () => {
    expect(parseCommitTypes("# header\n\nfeat\n fix \n# note\ndocs\n")).toEqual(["feat", "fix", "docs"])
  })
})
