import { describe, expect, test } from "bun:test"

import { readCommand } from "./read-command"

describe("readCommand", () => {
  test("reads every segment of a compound command", () => {
    expect(
      readCommand(`cd /x && env -u GH_TOKEN git switch -c "feat/2-x"; gh pr create --fill && gh pr merge 9`),
    ).toEqual([
      { kind: "branch", verb: "create", branch: "feat/2-x" },
      { kind: "pr-create" },
      { kind: "pr-merge", pr: 9 },
    ])
  })

  test("returns nothing for a command with no branch or pull request", () => {
    expect(readCommand("ls && echo done")).toEqual([])
    expect(readCommand("")).toEqual([])
  })
})
