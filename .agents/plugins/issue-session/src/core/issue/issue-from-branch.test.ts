import { describe, expect, test } from "bun:test"

import { issueFromBranch } from "./issue-from-branch"

const types = ["feat", "fix", "docs", "chore"]

describe("issueFromBranch", () => {
  test("reads the issue of a <type>/<N>-<slug> branch", () => {
    expect(issueFromBranch("feat/801-issue-session-plugin", types)).toBe(801)
    expect(issueFromBranch("fix/12-a", types)).toBe(12)
  })

  test("reads the issue of the app's claude/<N>-<slug>-<suffix> branch", () => {
    expect(issueFromBranch("claude/757-native-status-gate-1af833", types)).toBe(757)
  })

  test("ignores a type that is not in the list", () => {
    expect(issueFromBranch("wip/801-x", types)).toBeUndefined()
  })

  test("ignores a branch with no issue number", () => {
    expect(issueFromBranch("claude/angry-mahavira-b64a4c", types)).toBeUndefined()
    expect(issueFromBranch("main", types)).toBeUndefined()
    expect(issueFromBranch("feat/x-801", types)).toBeUndefined()
    expect(issueFromBranch("feat/801", types)).toBeUndefined()
    expect(issueFromBranch("", types)).toBeUndefined()
  })
})
