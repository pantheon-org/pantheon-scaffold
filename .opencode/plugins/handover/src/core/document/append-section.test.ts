import { describe, expect, test } from "bun:test"

import type { HandoverMeta } from "../types"
import { appendSection } from "./append-section"
import { renderHandover } from "./render-handover"

const meta: HandoverMeta = {
  handover: 1,
  id: "ho-20261214T025300Z-a1b2c3",
  status: "open",
  created: "2026-12-14T02:53:00.000Z",
  updated: "2026-12-14T02:53:00.000Z",
  reason: "quota",
  session: { id: "ses_abc", title: "Fix: the doctor verdict", directory: "/repo" },
}

describe("appendSection", () => {
  const text = renderHandover({ meta, facts: { mission: "Keep this" }, timeline: ["2026-12-14T02:53:00.000Z created"] })

  test("replaces a section of the same name instead of duplicating it", () => {
    const once = appendSection(text, "Completion", ["Closed by the next session"])
    const twice = appendSection(once, "Completion", ["Closed again"])
    expect(twice.match(/## Completion/g)).toHaveLength(1)
    expect(twice).toContain("Closed again")
  })
})
