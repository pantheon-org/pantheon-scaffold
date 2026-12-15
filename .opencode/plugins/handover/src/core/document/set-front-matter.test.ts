import { describe, expect, test } from "bun:test"

import type { HandoverMeta } from "../types"
import { parseHandover } from "./parse-handover"
import { renderHandover } from "./render-handover"
import { setFrontMatter } from "./set-front-matter"

const meta: HandoverMeta = {
  handover: 1,
  id: "ho-20261214T025300Z-a1b2c3",
  status: "open",
  created: "2026-12-14T02:53:00.000Z",
  updated: "2026-12-14T02:53:00.000Z",
  reason: "quota",
  session: { id: "ses_abc", title: "Fix: the doctor verdict", directory: "/repo", branch: "fix/303-doctor-verdict" },
}

describe("setFrontMatter", () => {
  const text = renderHandover({ meta, facts: { mission: "Keep this" }, timeline: ["2026-12-14T02:53:00.000Z created"] })

  test("replaces the close fields and keeps the body", () => {
    const updated = setFrontMatter(text, {
      ...meta,
      status: "completed",
      completed: { at: "2026-12-14T04:00:00.000Z", by: "agent:build", summary: "done" },
    })
    expect(parseHandover(updated).meta.status).toBe("completed")
    expect(parseHandover(updated).body).toContain("Keep this")
    expect(parseHandover(updated).timeline).toHaveLength(1)
  })

  test("adds front matter to text that had none", () => {
    const updated = setFrontMatter("Just a body.\n", meta)
    expect(parseHandover(updated).meta.id).toBe(meta.id)
    expect(parseHandover(updated).body).toBe("Just a body.\n")
  })
})
