import { describe, expect, test } from "bun:test"

import { DEFAULT_OPTIONS } from "../../src/opencode/config.js"
import { normaliseSnapshot, triggerWindows } from "../../src/opencode/quota.js"

const now = Date.parse("2026-12-14T02:53:00.000Z")
const options = { ...DEFAULT_OPTIONS }

const rows = [
  {
    id: "opencode-go.five_hour",
    providerId: "opencode-go",
    label: "5h",
    type: "quota",
    window: "five_hour",
    percentRemaining: 8,
    resetsAt: "2026-12-14T07:25:06.000Z",
  },
  { id: "opencode-go.weekly", providerId: "opencode-go", label: "Weekly", type: "quota", window: "week", percentRemaining: 40 },
]

describe("normaliseSnapshot", () => {
  test("reads the file the quota plugin writes", () => {
    const payload = {
      version: 2,
      entries: { "opencode-go|abc": { providerId: "opencode-go", rows: rows.map((row) => ({ login: "x", row })), okAtMs: now } },
    }
    const reading = normaliseSnapshot(payload, options, now, "file")
    expect(reading?.source).toBe("file")
    expect(reading?.stale).toBe(false)
    expect(triggerWindows(reading, options).map((window) => window.used_percent)).toEqual([92, 60])
  })

  test("reads the live snapshot the quota plugin serves over RPC", () => {
    const payload = {
      snapshot: {
        version: 6,
        providers: [{ providerId: "opencode-go", label: "Go", rows, okAtMs: now, refreshing: false }],
      },
    }
    const reading = normaliseSnapshot(payload, options, now, "rpc")
    expect(reading?.source).toBe("rpc")
    expect(triggerWindows(reading, options)[0]).toMatchObject({
      provider: "opencode-go",
      window: "five_hour",
      used_percent: 92,
      remaining_percent: 8,
      resets_at: "2026-12-14T07:25:06.000Z",
    })
  })

  test("ignores rows that do not report a percentage, and other providers", () => {
    const payload = {
      snapshot: {
        version: 6,
        providers: [
          { providerId: "copilot", rows: [{ type: "quota", window: "month", text: "Unlimited" }], okAtMs: now },
          {
            providerId: "opencode-go",
            rows: [
              { type: "balance", text: "$10 left" },
              { type: "usage", window: "month", used: 400, limit: 1000 },
            ],
            okAtMs: now,
          },
        ],
      },
    }
    expect(normaliseSnapshot(payload, options, now, "rpc")).toBeUndefined()
  })

  test("marks a snapshot older than the limit as stale", () => {
    const payload = {
      snapshot: {
        version: 6,
        providers: [{ providerId: "opencode-go", rows, okAtMs: now - 60 * 60_000, refreshing: false }],
      },
    }
    expect(normaliseSnapshot(payload, options, now, "rpc")?.stale).toBe(true)
  })

  test("returns nothing for a payload it does not recognise", () => {
    expect(normaliseSnapshot({ nope: true }, options, now, "file")).toBeUndefined()
    expect(normaliseSnapshot(null, options, now, "file")).toBeUndefined()
  })
})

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
})
