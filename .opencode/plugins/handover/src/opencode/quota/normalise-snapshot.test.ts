import { describe, expect, test } from "bun:test"

import { DEFAULT_OPTIONS } from "../config"
import { normaliseSnapshot } from "./normalise-snapshot"
import { triggerWindows } from "./trigger-windows"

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

  test("falls back to the label and checkedAtMs when a row has no window or okAtMs", () => {
    const payload = {
      snapshot: {
        providers: [
          {
            providerId: "opencode-go",
            checkedAtMs: now,
            rows: [{ label: "Monthly", type: "quota", percentRemaining: 75 }],
          },
        ],
      },
    }
    const reading = normaliseSnapshot(payload, options, now, "rpc")
    expect(reading?.windows[0]).toMatchObject({ window: "Monthly", used_percent: 25 })
    expect(reading?.stale).toBe(false)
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

  test("ignores a quota row with no window or label", () => {
    const payload = {
      snapshot: {
        providers: [{ providerId: "opencode-go", rows: [{ type: "quota", percentRemaining: 50 }], okAtMs: now }],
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
    expect(normaliseSnapshot({ snapshot: { providers: [{ providerId: "opencode-go", rows }] } }, options, now, "rpc")?.stale).toBe(true)
  })

  test("returns nothing for a payload it does not recognise", () => {
    expect(normaliseSnapshot({ nope: true }, options, now, "file")).toBeUndefined()
    expect(normaliseSnapshot(null, options, now, "file")).toBeUndefined()
  })
})
