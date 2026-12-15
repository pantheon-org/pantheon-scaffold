import { describe, expect, test } from "bun:test"

import { clamp } from "./clamp"

describe("clamp", () => {
  test("clamps long text and keeps short text", () => {
    expect(clamp(undefined, 10)).toBeUndefined()
    expect(clamp("  short  ", 10)).toBe("short")
    expect(clamp("0123456789abcdef", 10)).toBe("0123456789\n\n[truncated at 10 characters]")
  })
})
