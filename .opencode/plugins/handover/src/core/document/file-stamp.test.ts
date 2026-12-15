import { describe, expect, test } from "bun:test"

import { fileStamp } from "./file-stamp"

describe("fileStamp", () => {
  test("formats an ISO timestamp for a file name", () => {
    expect(fileStamp("2026-12-14T02:53:00.000Z")).toBe("20261214T025300Z")
  })

  test("returns a stable fallback for an unparseable timestamp", () => {
    expect(fileStamp("not a date")).toBe("00000000T000000Z")
  })
})
