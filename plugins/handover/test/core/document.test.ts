import { describe, expect, test } from "bun:test"

import {
  appendSection,
  handoverFileName,
  parseHandover,
  renderHandover,
  setFrontMatter,
  type HandoverMeta,
} from "../../src/core/document.js"

const meta: HandoverMeta = {
  handover: 1,
  id: "ho-20261214T025300Z-a1b2c3",
  status: "open",
  created: "2026-12-14T02:53:00.000Z",
  updated: "2026-12-14T02:53:00.000Z",
  reason: "quota",
  trigger: {
    provider: "opencode-go",
    window: "five_hour",
    used_percent: 92,
    remaining_percent: 8,
    resets_at: "2026-12-14T07:25:06.000Z",
  },
  session: {
    id: "ses_abc",
    title: "Fix: the doctor verdict",
    directory: "/repo",
    branch: "fix/303-doctor-verdict",
    outcome: "succeeded",
    transcript: "opencode --session ses_abc",
  },
}

describe("renderHandover", () => {
  test("writes front matter a parser reads back", () => {
    const text = renderHandover({
      meta,
      facts: {
        mission: "Make the doctor report unknown",
        state: "The type is added, the command is not wired",
        nextSteps: ["Wire the command", "Add the feature"],
        files: ["crates/scaffold-core/src/doctor.rs"],
        commands: ["cargo test -p scaffold-core --lib doctor"],
        questions: [],
      },
      timeline: ["2026-12-14T02:53:00.000Z created: 92% of the opencode-go five_hour window used"],
    })

    const parsed = parseHandover(text)
    expect(parsed.meta.id).toBe(meta.id)
    expect(parsed.meta.status).toBe("open")
    expect(parsed.meta.trigger?.used_percent).toBe(92)
    expect(parsed.meta.session?.title).toBe("Fix: the doctor verdict")
    expect(parsed.meta.session?.branch).toBe("fix/303-doctor-verdict")
    expect(parsed.timeline).toEqual(["2026-12-14T02:53:00.000Z created: 92% of the opencode-go five_hour window used"])
  })

  test("leaves no trailing whitespace before a nested block", () => {
    const text = renderHandover({ meta, facts: {} })
    expect(text.split("\n").filter((line) => /[ \t]+$/.test(line))).toEqual([])
  })

  test("keeps the sections a picking-up agent needs", () => {
    const text = renderHandover({ meta, facts: { nextSteps: ["Wire the command"] } })
    expect(text).toContain("## Mission")
    expect(text).toContain("## Where it stands")
    expect(text).toContain("## Next steps")
    expect(text).toContain("- [ ] Wire the command")
    expect(text).toContain("## Files touched")
    expect(text).toContain("## Commands run")
    expect(text).toContain("## How to pick this up")
    expect(text).toContain("`status: completed`")
    expect(text).toContain("> Session `ses_abc` in `/repo` on branch `fix/303-doctor-verdict`")
  })

  test("says what is missing instead of leaving a blank section", () => {
    const text = renderHandover({ meta, facts: {} })
    expect(text).toContain("_Not recorded")
    expect(text).toContain("Run `git status --short`")
  })

  test("quotes a title that YAML would otherwise read as a map", () => {
    const text = renderHandover({ meta: { ...meta, session: { ...meta.session, title: "fix: a thing #2" } }, facts: {} })
    expect(text).toContain('title: "fix: a thing #2"')
    expect(parseHandover(text).meta.session?.title).toBe("fix: a thing #2")
  })

  test("renders a completion block once the note is closed", () => {
    const closed: HandoverMeta = {
      ...meta,
      status: "completed",
      completed: {
        at: "2026-12-14T04:00:00.000Z",
        by: "agent:build",
        summary: "Wired the command and added the feature",
        evidence: ["cargo test -p scaffold-core --lib doctor"],
      },
    }
    const text = renderHandover({ meta: closed, facts: {} })
    expect(text).toContain("## Completion")
    expect(text).toContain("Wired the command and added the feature")
    expect(parseHandover(text).meta.status).toBe("completed")
  })
})

describe("handoverFileName", () => {
  test("sorts by age and keeps the title readable", () => {
    expect(handoverFileName(meta)).toBe("20261214T025300Z-fix-the-doctor-verdict.md")
  })

  test("falls back to the session id when the session has no title", () => {
    const nameless = { ...meta, session: { ...meta.session, title: undefined, id: "ses_abc" } }
    expect(handoverFileName(nameless)).toBe("20261214T025300Z-ses-abc.md")
  })
})

describe("editing an existing note", () => {
  const text = renderHandover({ meta, facts: { mission: "Keep this" }, timeline: ["2026-12-14T02:53:00.000Z created"] })

  test("setFrontMatter replaces the close fields and keeps the body", () => {
    const updated = setFrontMatter(text, {
      ...meta,
      status: "completed",
      completed: { at: "2026-12-14T04:00:00.000Z", by: "agent:build", summary: "done" },
    })
    expect(parseHandover(updated).meta.status).toBe("completed")
    expect(parseHandover(updated).body).toContain("Keep this")
    expect(parseHandover(updated).timeline).toHaveLength(1)
  })

  test("appendSection replaces a section of the same name instead of duplicating it", () => {
    const once = appendSection(text, "Completion", ["Closed by the next session"])
    const twice = appendSection(once, "Completion", ["Closed again"])
    expect(twice.match(/## Completion/g)).toHaveLength(1)
    expect(twice).toContain("Closed again")
  })
})
