import { describe, expect, test } from "bun:test"

import { DEFAULT_OPTIONS } from "./constants"
import { readOptions } from "./read-options"

describe("readOptions", () => {
  test("returns the defaults with no configuration", () => {
    expect(readOptions(undefined)).toEqual(DEFAULT_OPTIONS)
    expect(readOptions({})).toEqual(DEFAULT_OPTIONS)
  })

  test("reads every option and trims strings and lists", () => {
    const options = readOptions({
      enabled: false,
      directory: " notes ",
      provider: " other ",
      windows: [" week ", ""],
      thresholdPercent: 80,
      pollMs: 30_000,
      refreshMinutes: 5,
      maxSnapshotAgeMs: 120_000,
      quotaRpcTimeoutMs: 500,
      includeChildSessions: true,
      busyMaxAgeMs: 120_000,
      redact: false,
      maxFieldChars: 1_000,
      debug: true,
    })
    expect(options).toMatchObject({
      enabled: false,
      directory: "notes",
      provider: "other",
      windows: ["week"],
      thresholdPercent: 80,
      pollMs: 30_000,
      refreshMinutes: 5,
      maxSnapshotAgeMs: 120_000,
      quotaRpcTimeoutMs: 500,
      includeChildSessions: true,
      busyMaxAgeMs: 120_000,
      redact: false,
      maxFieldChars: 1_000,
      debug: true,
    })
  })

  test("clamps numbers and ignores invalid values", () => {
    const options = readOptions({
      thresholdPercent: 200,
      pollMs: 1,
      refreshMinutes: "soon",
      maxSnapshotAgeMs: Number.NaN,
      quotaRpcTimeoutMs: 99_999,
      busyMaxAgeMs: 1,
      maxFieldChars: 10,
      directory: "   ",
      windows: "month",
      enabled: "yes",
    })
    expect(options.thresholdPercent).toBe(100)
    expect(options.pollMs).toBe(5_000)
    expect(options.refreshMinutes).toBe(DEFAULT_OPTIONS.refreshMinutes)
    expect(options.maxSnapshotAgeMs).toBe(DEFAULT_OPTIONS.maxSnapshotAgeMs)
    expect(options.quotaRpcTimeoutMs).toBe(10_000)
    expect(options.busyMaxAgeMs).toBe(60_000)
    expect(options.maxFieldChars).toBe(500)
    expect(options.directory).toBe(DEFAULT_OPTIONS.directory)
    expect(options.windows).toEqual(DEFAULT_OPTIONS.windows)
    expect(options.enabled).toBe(DEFAULT_OPTIONS.enabled)
  })
})
