import { describe, expect, test } from "bun:test"

import { DEFAULT_OPTIONS } from "../config"
import { triggerWindows } from "./trigger-windows"

const now = Date.parse("2026-12-14T02:53:00.000Z")
const options = { ...DEFAULT_OPTIONS }

describe("triggerWindows", () => {
  const reading = {
    source: "rpc" as const,
    checkedAt: now,
    stale: false,
    windows: [
      { provider: "opencode-go", window: "five_hour", used_percent: 92, remaining_percent: 8, resets_at: "a" },
      { provider: "opencode-go", window: "month", used_percent: 40, remaining_percent: 60, resets_at: "b" },
    ],
  }

  test("puts the least room first", () => {
    expect(triggerWindows(reading, options).map((window) => window.window)).toEqual(["five_hour", "month"])
  })

  test("ignores a window the options leave out", () => {
    const onlyMonth = { ...options, windows: ["month"] }
    expect(triggerWindows(reading, onlyMonth)).toHaveLength(1)
    expect(triggerWindows(reading, onlyMonth)[0].window).toBe("month")
  })

  test("an empty window list means every window counts", () => {
    expect(triggerWindows(reading, { ...options, windows: [] })).toHaveLength(2)
  })

  test("returns nothing without a reading", () => {
    expect(triggerWindows(undefined, options)).toEqual([])
  })
})
