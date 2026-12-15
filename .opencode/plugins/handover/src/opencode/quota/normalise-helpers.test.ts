import { describe, expect, test } from "bun:test"

import { findProvider } from "./find-provider"
import { finiteNumber } from "./finite-number"
import { isRecord } from "./is-record"
import { round } from "./round"

describe("quota helpers", () => {
  test("finds a provider in either snapshot shape", () => {
    expect(findProvider({ providers: [{ providerId: "p", rows: [] }] }, "p")).toBeDefined()
    expect(findProvider({ entries: { a: { providerId: "p", rows: [] } } }, "p")).toBeDefined()
    expect(findProvider({ entries: "nope" }, "p")).toBeUndefined()
    expect(findProvider({ providers: [{ providerId: "other", rows: [] }] }, "p")).toBeUndefined()
  })

  test("recognises records and finite numbers", () => {
    expect(isRecord({})).toBe(true)
    expect(isRecord([])).toBe(false)
    expect(isRecord(null)).toBe(false)
    expect(finiteNumber(1)).toBe(1)
    expect(finiteNumber(Number.NaN)).toBeUndefined()
    expect(finiteNumber("1")).toBeUndefined()
    expect(round(92.345)).toBe(92.3)
  })
})
