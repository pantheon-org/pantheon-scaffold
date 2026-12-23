import { describe, expect, test } from "bun:test"

import { unwrap } from "./unwrap"

describe("unwrap", () => {
  test("drops leading variable assignments", () => {
    expect(unwrap(["FOO=1", "BAR=x", "git", "status"])).toEqual(["git", "status"])
  })

  test("drops env and its options", () => {
    expect(unwrap(["env", "-u", "GH_TOKEN", "A=1", "gh", "pr", "create"])).toEqual(["gh", "pr", "create"])
    expect(unwrap(["env", "-i", "git", "branch"])).toEqual(["git", "branch"])
  })

  test("drops command, exec, time, nice and sudo", () => {
    expect(unwrap(["command", "git", "x"])).toEqual(["git", "x"])
    expect(unwrap(["sudo", "nice", "time", "exec", "git", "x"])).toEqual(["git", "x"])
  })

  test("leaves anything else alone", () => {
    expect(unwrap(["git", "switch"])).toEqual(["git", "switch"])
    expect(unwrap([])).toEqual([])
  })
})
