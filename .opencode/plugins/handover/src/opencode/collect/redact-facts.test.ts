import { describe, expect, test } from "bun:test"

import { redactFacts } from "./redact-facts"

describe("redactFacts", () => {
  test("redacts every quoted field and leaves missing fields missing", () => {
    expect(redactFacts({})).toEqual({
      mission: undefined,
      state: undefined,
      nextSteps: undefined,
      files: undefined,
      commands: undefined,
      questions: undefined,
    })
    const facts = redactFacts({
      mission: "ghp_abcdefghijklmnopqrstuvwxyz0123",
      state: "ok",
      nextSteps: ["ghp_abcdefghijklmnopqrstuvwxyz0123"],
      files: ["a.ts"],
      commands: ["echo ghp_abcdefghijklmnopqrstuvwxyz0123"],
      questions: ["ghp_abcdefghijklmnopqrstuvwxyz0123"],
    })
    expect(JSON.stringify(facts)).not.toContain("ghp_")
    expect(facts.files).toEqual(["a.ts"])
  })
})
