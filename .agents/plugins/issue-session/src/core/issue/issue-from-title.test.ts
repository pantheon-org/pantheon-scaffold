import { describe, expect, test } from "bun:test"

import { issueFromTitle } from "./issue-from-title"

describe("issueFromTitle", () => {
  test("reads #N at the start of a title", () => {
    expect(issueFromTitle("#801 issue-session plugin")).toBe(801)
    expect(issueFromTitle("  #7: fix it")).toBe(7)
  })

  test("ignores #N elsewhere, a Jira key or no title", () => {
    expect(issueFromTitle("Fix #801")).toBeUndefined()
    expect(issueFromTitle("CC-1234 work")).toBeUndefined()
    expect(issueFromTitle("#12a")).toBeUndefined()
    expect(issueFromTitle(undefined)).toBeUndefined()
  })
})
