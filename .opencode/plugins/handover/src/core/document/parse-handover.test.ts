import { describe, expect, test } from "bun:test"

import { parseHandover } from "./parse-handover"

describe("parseHandover", () => {
  test("returns the text as the body when there is no front matter", () => {
    const parsed = parseHandover("## Mission\n\nNothing here.\n")
    expect(parsed.meta).toEqual({})
    expect(parsed.body).toContain("## Mission")
    expect(parsed.timeline).toEqual([])
  })

  test("reads nested maps, flow sequences and malformed quotes", () => {
    const text = [
      "---",
      "handover: 1",
      "# a comment",
      "this line has no separator",
      "blank:",
      'title: "unterminated',
      "completed:",
      "  evidence: [\"a, b\", c]",
      "---",
      "",
      "## Timeline",
      "",
      "- one",
      "- two",
      "",
      "## Completion",
      "",
      "Done.",
    ].join("\n")
    const parsed = parseHandover(text)
    expect(parsed.meta.handover).toBe(1)
    expect((parsed.meta as Record<string, unknown>).blank).toEqual({})
    expect((parsed.meta as Record<string, unknown>).title).toBe('"unterminated')
    expect((parsed.meta.completed as { evidence?: string[] }).evidence).toEqual(["a, b", "c"])
    expect(parsed.timeline).toEqual(["one", "two"])
    expect(parsed.completion).toBe("Done.")
  })

  test("reads booleans, nulls, numbers and empty sequences", () => {
    const text = [
      "---",
      "enabled: true",
      "disabled: false",
      "nothing: null",
      "missing: ~",
      "empty: []",
      "count: 3.5",
      "items: [1, true, \"x\"]",
      "unclosed: [a, b",
      "---",
      "",
    ].join("\n")
    const meta = parseHandover(text).meta as Record<string, unknown>
    expect(meta.enabled).toBe(true)
    expect(meta.disabled).toBe(false)
    expect(meta.nothing).toBeNull()
    expect(meta.missing).toBeNull()
    expect(meta.empty).toEqual([])
    expect(meta.count).toBe(3.5)
    expect(meta.items).toEqual([1, true, "x"])
    expect(meta.unclosed).toEqual(["a", "b"])
  })
})
