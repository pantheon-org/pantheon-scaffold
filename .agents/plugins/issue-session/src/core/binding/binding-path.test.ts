import { describe, expect, test } from "bun:test"

import { bindingPath } from "./binding-path"

describe("bindingPath", () => {
  test("puts the record under issue-sessions in the git common directory", () => {
    expect(bindingPath("/repo/.git", "abc-123_X")).toBe("/repo/.git/issue-sessions/abc-123_X.json")
  })

  test("keeps a session id from leaving the folder", () => {
    expect(bindingPath("/repo/.git", "../../etc/x")).toBe("/repo/.git/issue-sessions/______etc_x.json")
  })
})
