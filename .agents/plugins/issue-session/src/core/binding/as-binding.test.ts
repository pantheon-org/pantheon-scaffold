import { describe, expect, test } from "bun:test"

import { asBinding } from "./as-binding"

describe("asBinding", () => {
  test("accepts a full record", () => {
    const value = {
      issue: 8,
      source: "branch",
      pr: 9,
      prState: "OPEN",
      blockers: [3],
      titleOptOut: true,
      contextListed: [".context/a.md"],
    }
    expect(asBinding(value) as unknown).toEqual(value)
  })

  test("fills the defaults of a minimal record and drops unknown fields", () => {
    expect(asBinding({ issue: 8, source: "title", other: 1 })).toEqual({
      issue: 8,
      source: "title",
      blockers: [],
      titleOptOut: false,
    })
  })

  test("rejects anything else", () => {
    expect(asBinding(null)).toBeUndefined()
    expect(asBinding([])).toBeUndefined()
    expect(asBinding({ issue: "8", source: "branch" })).toBeUndefined()
    expect(asBinding({ issue: 0, source: "branch" })).toBeUndefined()
    expect(asBinding({ issue: 8, source: "guess" })).toBeUndefined()
    expect(asBinding({ issue: 8, source: "branch", pr: -1 })).toBeUndefined()
    expect(asBinding({ issue: 8, source: "branch", prState: "DRAFT" })).toBeUndefined()
    expect(asBinding({ issue: 8, source: "branch", blockers: ["x"] })).toBeUndefined()
    expect(asBinding({ issue: 8, source: "branch", titleOptOut: "yes" })).toBeUndefined()
    expect(asBinding({ issue: 8, source: "branch", contextListed: [1] })).toBeUndefined()
  })
})
