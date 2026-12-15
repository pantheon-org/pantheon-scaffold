import { describe, expect, test } from "bun:test"

import plugin, * as entry from "./index"

describe("the plugin entry", () => {
  test("exports the default plugin and its helpers", () => {
    expect(plugin.id).toBe("pantheon.handover")
    expect(typeof plugin.setup).toBe("function")
    expect(entry.default).toBe(plugin)
    expect(typeof entry.readOptions).toBe("function")
  })
})
