import { describe, expect, test } from "bun:test"

import { DEFAULT_OPTIONS } from "../config"
import type { SessionInfoLike } from "../types"
import { isBusy } from "./is-busy"

const now = Date.parse("2026-12-14T02:53:00.000Z")

const session = (overrides: Partial<SessionInfoLike> = {}): SessionInfoLike => {
  return {
    id: "ses_abc",
    title: "Fix the doctor verdict",
    time: { created: now - 60_000, updated: now, busy: now - 1_000, idle: now - 5_000 },
    location: { directory: "/repo" },
    ...overrides,
  }
}

describe("isBusy", () => {
  test("a session that is running is busy", () => {
    expect(isBusy(session(), now, DEFAULT_OPTIONS.busyMaxAgeMs)).toBe(true)
  })

  test("a session that ended after it started is idle", () => {
    const idle = session({ time: { created: 0, updated: now, busy: now - 5000, idle: now - 1000 } })
    expect(isBusy(idle, now, DEFAULT_OPTIONS.busyMaxAgeMs)).toBe(false)
  })

  test("a session with no busy mark is not in flight", () => {
    expect(isBusy(session({ time: { created: 0, updated: now } }), now, DEFAULT_OPTIONS.busyMaxAgeMs)).toBe(false)
  })

  test("a leftover busy mark from a crash is not in flight either", () => {
    const old = session({ time: { created: 0, updated: now, busy: now - 24 * 60 * 60_000 } })
    expect(isBusy(old, now, DEFAULT_OPTIONS.busyMaxAgeMs)).toBe(false)
  })

  test("an archived session is never in flight", () => {
    expect(isBusy(session({ time: { created: 0, updated: now, busy: now, archived: now } }), now, 60_000)).toBe(false)
  })
})
