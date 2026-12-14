import { describe, expect, test } from "bun:test"

import { redactSecrets } from "../../src/core/redact.js"

/**
 * Built from parts so the fixture is not itself a credential-shaped literal: a secret scanner
 * reads the file, and a test that looks like a leak costs the whole secret-scan job.
 */
const fake = (prefix: string, body: string): string => `${prefix}${body.repeat(2)}`
const github = fake("ghp_", "abcdefghijklmnopqrstuvwxyz01")
const apiKey = fake("sk-proj-", "abcdefghijklmnopqrstuvwxyz")
const aws = `AKIA${"Q7X2M9P4R8T1V6Z3"}`
const bearer = fake("Bearer ", "abcdefghijklmnopqrstuvwxyz")
const connection = ["postgres://", "admin", ":", "hunter2", "@db.internal:5432/app"].join("")

describe("redactSecrets", () => {
  test.each([
    ["a github token", `export GITHUB_TOKEN=${github}`, github],
    ["an api key", `OPENAI_API_KEY=${apiKey}`, apiKey],
    ["an aws key", `aws_access_key_id = ${aws}`, aws],
    ["a bearer token", `Authorization: ${bearer}`, bearer],
    ["a connection string", connection, "hunter2"],
  ])("removes %s", (_label, input, secret) => {
    const result = redactSecrets(input)
    expect(result).not.toContain(secret)
    expect(result).toContain("[redacted")
  })

  test("keeps the sentence around it readable", () => {
    const result = redactSecrets("The deploy failed because PASSWORD=hunter2hunter2 was rejected")
    expect(result).toContain("The deploy failed because")
    expect(result).toContain("was rejected")
  })

  test("leaves ordinary prose alone", () => {
    const text = "Run `cargo test -p scaffold-core` and check the doctor reports unknown."
    expect(redactSecrets(text)).toBe(text)
  })
})
