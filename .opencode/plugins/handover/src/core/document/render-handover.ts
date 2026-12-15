import type { HandoverFacts, HandoverMeta } from "../types"
import { NOT_RECORDED } from "./constants"
import { oneLine } from "./one-line"
import { renderFrontMatter } from "./render-front-matter"

export interface RenderInput {
  meta: HandoverMeta
  facts: HandoverFacts
  /** One line per event, oldest first; the writer appends to it and never rewrites it. */
  timeline?: string[]
}

/** Render a note: front matter, then the sections, then the timeline. */
export const renderHandover = (input: RenderInput): string => {
  const { meta, facts } = input
  const timeline = input.timeline ?? []
  const lines: string[] = []

  lines.push(`# ${oneLine(meta.session.title) || "Session handover"}`, "")
  lines.push(
    `> Handover \`${meta.id}\` · status **${meta.status}** · written ${meta.created}` +
      (meta.status === "completed" && meta.completed ? ` · completed ${meta.completed.at}` : ""),
  )
  lines.push(
    `> Session \`${meta.session.id}\` in \`${meta.session.directory}\`` +
      (meta.session.branch ? ` on branch \`${meta.session.branch}\`` : ""),
  )
  if (meta.trigger) {
    lines.push(
      `> Taken because the ${meta.trigger.provider} \`${meta.trigger.window}\` window was ` +
        `${meta.trigger.used_percent}% used (${meta.trigger.remaining_percent}% left` +
        `${meta.trigger.resets_at ? `, resets ${meta.trigger.resets_at}` : ""}).`,
    )
  }
  lines.push("")

  lines.push("## Mission", "", facts.mission?.trim() || NOT_RECORDED, "")
  lines.push("## Where it stands", "", facts.state?.trim() || NOT_RECORDED, "")

  lines.push("## Next steps", "")
  if (facts.nextSteps?.length) {
    for (const step of facts.nextSteps) lines.push(`- [ ] ${oneLine(step)}`)
  } else {
    lines.push("- [ ] Read the transcript and write the next steps down before starting work.")
  }
  lines.push("")

  lines.push("## Files touched", "")
  if (facts.files?.length) {
    for (const file of facts.files) lines.push(`- \`${file}\``)
  } else {
    lines.push("- Not recorded: run `git status --short` in the session directory.")
  }
  lines.push("")

  lines.push("## Commands run", "")
  if (facts.commands?.length) {
    lines.push("```sh")
    for (const command of facts.commands) lines.push(command)
    lines.push("```")
  } else {
    lines.push("- Not recorded.")
  }
  lines.push("")

  lines.push("## Open questions", "")
  if (facts.questions?.length) {
    for (const question of facts.questions) lines.push(`- ${oneLine(question)}`)
  } else {
    lines.push("- None recorded.")
  }
  lines.push("")

  lines.push("## How to pick this up", "")
  lines.push("1. Read this note in full, then the transcript named above.")
  lines.push(
    `2. Run \`git status --short\` and \`git diff\` in \`${meta.session.directory}\`. ` +
      "The working tree is the truth about files; this note is the truth about intent.",
  )
  lines.push("3. Work the next steps in order. Record anything you change your mind about in the timeline.")
  lines.push(
    "4. When every next step is done, or dropped with the reason written down, close this note: " +
      "set `status: completed` and fill `completed.at`, `completed.by` and `completed.summary`.",
  )
  lines.push("")

  if (timeline.length) {
    lines.push("## Timeline", "")
    for (const entry of timeline) lines.push(`- ${oneLine(entry)}`)
    lines.push("")
  }

  if (meta.status === "completed" && meta.completed) {
    lines.push("## Completion", "")
    lines.push(`Closed ${meta.completed.at} by ${meta.completed.by}: ${oneLine(meta.completed.summary)}`)
    if (meta.completed.evidence?.length) {
      lines.push("")
      for (const item of meta.completed.evidence) lines.push(`- ${oneLine(item)}`)
    }
    lines.push("")
  }

  return `${renderFrontMatter(meta)}\n${lines.join("\n").replace(/\n{3,}/g, "\n\n").trimEnd()}\n`
}
