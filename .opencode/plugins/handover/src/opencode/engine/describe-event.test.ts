import { describe, expect, test } from "bun:test"

import { describeEvent } from "./describe-event"

const trigger = { provider: "opencode-go", window: "five_hour", used_percent: 92, remaining_percent: 8 }

describe("describeEvent", () => {
  test("describes a quota creation and refresh", () => {
    expect(describeEvent("now", "quota", trigger, false, 3)).toBe(
      "now created: 92% of the opencode-go five_hour window used; 3 messages in the session",
    )
    expect(describeEvent("now", "quota", trigger, true, 3)).toContain("now refreshed:")
  })

  test("names the command and manual reasons", () => {
    expect(describeEvent("now", "command", undefined, false, 1)).toContain("written on request (/handover)")
    expect(describeEvent("now", "manual", undefined, false, 1)).toContain("written on request; 1 messages")
  })
})
