import { describe, expect, test } from "bun:test"

import { prFromOutput } from "./pr-from-output"

describe("prFromOutput", () => {
  test("finds the PR URL in a string or in a structured response", () => {
    expect(prFromOutput("https://github.com/o/r/pull/12\n")).toBe(12)
    expect(prFromOutput({ stdout: "Created https://github.com/o/r/pull/34", stderr: "" })).toBe(34)
  })

  test("finds nothing when no URL was printed", () => {
    expect(prFromOutput({ stdout: "" })).toBeUndefined()
    expect(prFromOutput(undefined)).toBeUndefined()
  })
})
