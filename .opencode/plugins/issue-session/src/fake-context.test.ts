import { describe, expect, test } from "bun:test"

import { fakeContext } from "./fake-context"

describe("fakeContext", () => {
  test("hands back registrations that can be disposed", async () => {
    const fake = fakeContext("/w", {})
    await (await fake.ctx.tool.hook("execute.before", () => {})).dispose()
    await (await fake.ctx.tool.transform(() => {})).dispose()
    expect(Object.keys(fake.hooks)).toEqual(["tool.execute.before"])
  })

  test("keeps a renamed title for the next read", async () => {
    const fake = fakeContext("/w", { s1: { id: "s1", title: "old" } })
    await fake.ctx.session.update({ sessionID: "s1", title: "new" })
    expect((await fake.ctx.session.get({ sessionID: "s1" })).title).toBe("new")
  })
})
