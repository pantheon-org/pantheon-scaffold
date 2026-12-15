import { describe, expect, test } from "bun:test"

import type { HandoverMeta } from "../types"
import { handoverFileName } from "./handover-file-name"

const meta: HandoverMeta = {
  handover: 1,
  id: "ho-20261214T025300Z-a1b2c3",
  status: "open",
  created: "2026-12-14T02:53:00.000Z",
  updated: "2026-12-14T02:53:00.000Z",
  reason: "quota",
  session: {
    id: "ses_abc",
    title: "Fix: the doctor verdict",
    directory: "/repo",
    branch: "fix/303-doctor-verdict",
  },
}

describe("handoverFileName", () => {
  test("sorts by age and keeps the title readable", () => {
    expect(handoverFileName(meta)).toBe("20261214T025300Z-fix-the-doctor-verdict.md")
  })

  test("falls back to the session id when the session has no title", () => {
    const nameless = { ...meta, session: { ...meta.session, title: undefined, id: "ses_abc" } }
    expect(handoverFileName(nameless)).toBe("20261214T025300Z-ses-abc.md")
  })
})
