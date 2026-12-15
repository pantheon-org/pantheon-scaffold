import { describe, expect, test } from "bun:test"

import { DEFAULT_OPTIONS } from "../config"
import type { MessageLike, PluginContext, SessionInfoLike } from "../types"
import { collectHandover } from "./collect-handover"

const now = Date.parse("2026-12-14T02:53:00.000Z")

const context = (messages: MessageLike[], branch = "fix/303-doctor-verdict"): PluginContext => {
  return {
    location: { directory: "/repo" },
    session: {
      context: async () => messages,
    },
    vcs: {
      get: async () => ({ data: { branch: { current: branch, default: "main" } } }),
    },
  } as unknown as PluginContext
}

const session = (overrides: Partial<SessionInfoLike> = {}): SessionInfoLike => {
  return {
    id: "ses_abc",
    title: "Fix the doctor verdict",
    time: { created: now - 60_000, updated: now, busy: now - 1_000, idle: now - 5_000 },
    location: { directory: "/repo" },
    ...overrides,
  }
}

const conversation: MessageLike[] = [
  { type: "user", text: "Make the doctor report unknown instead of invalid." },
  {
    type: "assistant",
    content: [
      { type: "text", text: "I will add the verdict first." },
      {
        type: "tool",
        name: "todowrite",
        state: {
          status: "completed",
          input: {
            todos: [
              { content: "Add the unknown verdict", status: "completed" },
              { content: "Wire it into the command", status: "pending" },
            ],
          },
        },
      },
      { type: "tool", name: "edit", state: { status: "completed", input: { filePath: "crates/scaffold-core/src/doctor.rs" } } },
      { type: "tool", name: "bash", state: { status: "completed", input: { command: "cargo test -p scaffold-core --lib doctor" } } },
    ],
  },
  { type: "user", text: "The token is ghp_abcdefghijklmnopqrstuvwxyz0123, do not lose it." },
  { type: "idle", outcome: "succeeded" },
]

describe("collectHandover", () => {
  test("records the first request as the mission and the last exchange as the state", async () => {
    const collected = await collectHandover(context(conversation), session(), DEFAULT_OPTIONS, now)
    expect(collected.facts.mission).toBe("Make the doctor report unknown instead of invalid.")
    expect(collected.facts.state).toContain("The token is")
    expect(collected.facts.state).toContain("Last assistant message")
    expect(collected.facts.state).toContain("succeeded")
    expect(collected.messages).toBe(4)
  })

  test("takes the pending todos as the next steps", async () => {
    const collected = await collectHandover(context(conversation), session(), DEFAULT_OPTIONS, now)
    expect(collected.facts.nextSteps).toEqual(["Wire it into the command"])
  })

  test("shortens a path inside the session directory to the path a diff shows", async () => {
    const absolute: MessageLike[] = [
      { type: "user", text: "Edit it" },
      {
        type: "assistant",
        content: [
          {
            type: "tool",
            name: "edit",
            state: { input: { filePath: "/repo/crates/scaffold-core/src/doctor.rs" } },
          },
        ],
      },
    ]
    const collected = await collectHandover(context(absolute), session(), DEFAULT_OPTIONS, now)
    expect(collected.facts.files).toEqual(["crates/scaffold-core/src/doctor.rs"])
  })

  test("collects the files a tool changed and the commands that ran", async () => {
    const collected = await collectHandover(context(conversation), session(), DEFAULT_OPTIONS, now)
    expect(collected.facts.files).toEqual(["crates/scaffold-core/src/doctor.rs"])
    expect(collected.facts.commands).toEqual(["cargo test -p scaffold-core --lib doctor"])
  })

  test("says the session was still running", async () => {
    const collected = await collectHandover(context(conversation), session(), DEFAULT_OPTIONS, now)
    expect(collected.facts.state).toContain("still running")
  })

  test("redacts a credential before it reaches the note", async () => {
    const collected = await collectHandover(context(conversation), session(), DEFAULT_OPTIONS, now)
    expect(JSON.stringify(collected.facts)).not.toContain("ghp_abcdefghijklmnopqrstuvwxyz0123")
    expect(collected.facts.state).toContain("[redacted github token]")
  })

  test("keeps the session header the picking-up agent needs", async () => {
    const collected = await collectHandover(context(conversation), session(), DEFAULT_OPTIONS, now)
    expect(collected.session).toMatchObject({
      id: "ses_abc",
      title: "Fix the doctor verdict",
      directory: "/repo",
      branch: "fix/303-doctor-verdict",
      transcript: "opencode --session ses_abc",
    })
  })

  test("records something even when the transcript cannot be read", async () => {
    const broken = {
      ...context([]),
      session: { context: async () => Promise.reject(new Error("database is gone")) },
    } as unknown as PluginContext
    const collected = await collectHandover(broken, session(), DEFAULT_OPTIONS, now)
    expect(collected.facts.state).toContain("no message")
    expect(collected.session.id).toBe("ses_abc")
  })

  test("adds a step when every recorded todo is complete", async () => {
    const done: MessageLike[] = [
      { type: "user", text: "Finish it" },
      {
        type: "assistant",
        content: [
          { type: "tool", name: "todowrite", state: { input: { todos: [{ content: "Only step", status: "completed" }] } } },
        ],
      },
    ]
    const collected = await collectHandover(context(done), session(), DEFAULT_OPTIONS, now)
    expect(collected.facts.nextSteps).toEqual(["Verify the finished work and close this handover."])
  })

  test("leaves credentials alone when redaction is off and records a failed execution", async () => {
    const failed: MessageLike[] = [
      { type: "user", text: "The token is ghp_abcdefghijklmnopqrstuvwxyz0123" },
      { type: "idle", error: { message: "rate limit reached" } },
    ]
    const collected = await collectHandover(
      context(failed),
      session({ title: "ghp_abcdefghijklmnopqrstuvwxyz0123", model: { providerID: "p", id: "m" } }),
      { ...DEFAULT_OPTIONS, redact: false },
      now,
    )
    expect(collected.facts.mission).toContain("ghp_")
    expect(collected.facts.questions).toEqual(["rate limit reached"])
    expect(collected.session.model).toBe("p/m")
  })
})
