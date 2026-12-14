/**
 * The handover document: its front matter, its sections and its timeline.
 *
 * Nothing here knows about OpenCode. The document is plan Markdown plus a YAML front matter a
 * person or another agent can edit by hand, so the same files can be written by one harness and
 * picked up by another.
 */

export type HandoverStatus = "open" | "completed"

export type HandoverReason = "quota" | "manual" | "command"

/** The quota window that was close to its limit when the note was written. */
export interface HandoverTrigger {
  provider: string
  window: string
  used_percent: number
  remaining_percent: number
  resets_at?: string
}

export interface HandoverSession {
  id: string
  title?: string
  directory: string
  branch?: string
  outcome?: string
  agent?: string
  model?: string
  parent_id?: string
  /** The command that reopens the session in the harness that wrote the note. */
  transcript?: string
}

export interface CompletionRecord {
  at: string
  by: string
  summary: string
  evidence?: string[]
}

export interface HandoverMeta {
  handover: 1
  id: string
  status: HandoverStatus
  created: string
  updated: string
  reason: HandoverReason
  trigger?: HandoverTrigger
  session: HandoverSession
  completed?: CompletionRecord
}

/**
 * What the note says about the work. Every field is optional because a note may be written from
 * a transcript that does not carry it; a missing field is written out as "not recorded" rather
 * than left out, so the picking-up agent can tell the difference between "nothing happened" and
 * "nobody looked".
 */
export interface HandoverFacts {
  mission?: string
  state?: string
  nextSteps?: string[]
  files?: string[]
  commands?: string[]
  questions?: string[]
}

export interface RenderInput {
  meta: HandoverMeta
  facts: HandoverFacts
  /** One line per event, oldest first; the writer appends to it and never rewrites it. */
  timeline?: string[]
}

export interface ParsedHandover {
  meta: Partial<HandoverMeta>
  body: string
  /** The lines under `## Timeline`, without the heading. */
  timeline: string[]
  /** The whole section after `## Completion`, when the note is closed. */
  completion?: string
}

const FRONT_MATTER = /^---\r?\n([\s\S]*?)\r?\n---\r?\n/

const TIMELINE = /\n## Timeline\r?\n([\s\S]*?)(?=\n## [A-Z]|$)/

const COMPLETION = /\n## Completion\r?\n([\s\S]*?)(?=\n## [A-Z]|$)/

/** Render a note: front matter, then the sections, then the timeline. */
export function renderHandover(input: RenderInput): string {
  const { meta, facts } = input
  const timeline = input.timeline ?? []
  const lines: string[] = []

  lines.push(`# ${oneLine(meta.session.title) || "Session handover"}`, "")
  lines.push(
    `> Handover \`${meta.id}\` · status **${meta.status}** · written ${meta.created}` +
      (meta.status === "completed" && meta.completed ? ` · completed ${meta.completed.at}` : ""),
  )
  lines.push(`> Session \`${meta.session.id}\` in \`${meta.session.directory}\`` +
    (meta.session.branch ? ` on branch \`${meta.session.branch}\`` : ""))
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

/** Read a note back: the front matter, the body and the timeline the writer must preserve. */
export function parseHandover(text: string): ParsedHandover {
  const match = text.match(FRONT_MATTER)
  const meta = match ? (parseYaml(match[1]) as Partial<HandoverMeta>) : {}
  const body = match ? text.slice(match[0].length) : text
  const timelineBlock = body.match(TIMELINE)
  const completionBlock = body.match(COMPLETION)
  const timeline = timelineBlock
    ? timelineBlock[1]
        .split(/\r?\n/)
        .map((line) => line.replace(/^\s*-\s?/, "").trim())
        .filter(Boolean)
    : []
  return { meta, body, timeline, completion: completionBlock?.[1]?.trim() }
}

/** `20261214T025300Z` from an ISO timestamp, for the file name. */
export function fileStamp(iso: string): string {
  const date = new Date(iso)
  if (Number.isNaN(date.getTime())) return "00000000T000000Z"
  return date.toISOString().replace(/[-:]/g, "").replace(/\.\d{3}/, "")
}

/** A file name that sorts by age and stays readable: `20261214T025300Z-fix-doctor-verdict.md`. */
export function handoverFileName(meta: HandoverMeta, maxSlug = 48): string {
  const base = oneLine(meta.session.title) || meta.session.id
  const slug = base
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, maxSlug)
    .replace(/-+$/, "")
  return `${fileStamp(meta.created)}-${slug || "session"}.md`
}

/**
 * Build the next revision's meta from the note it replaces: the id, the creation time and the
 * reason survive, and the status is reopened only by an explicit close.
 */
export function reviseMeta(previous: HandoverMeta, next: Omit<HandoverMeta, "handover" | "id" | "created" | "status">, status: HandoverStatus = "open"): HandoverMeta {
  return {
    ...next,
    handover: 1,
    id: previous.id,
    created: previous.created,
    status,
  }
}

const NOT_RECORDED = "_Not recorded: the session did not carry it. Read the transcript._"

function oneLine(value: string | undefined): string {
  return (value ?? "").replace(/\s+/g, " ").trim()
}

/** Replace a note's front matter and keep its body, for a close that must not rewrite the record. */
export function setFrontMatter(text: string, meta: HandoverMeta): string {
  const match = text.match(FRONT_MATTER)
  const body = match ? text.slice(match[0].length) : text
  return `${renderFrontMatter(meta)}\n${body.replace(/^\n+/, "")}`
}

/** Append a section, replacing the one of that name so a close is idempotent. */
export function appendSection(text: string, title: string, content: string[]): string {
  const pattern = new RegExp(`\\n## ${title}\\r?\\n[\\s\\S]*?(?=\\n## [A-Z]|$)`)
  const stripped = text.replace(pattern, "")
  return `${stripped.trimEnd()}\n\n## ${title}\n\n${content.join("\n")}\n`
}

export function renderFrontMatter(meta: HandoverMeta): string {
  const entries = Object.entries(meta).filter(([, value]) => value !== undefined)
  const rendered = entries
    .map(([key, value]) => {
      const renderedValue = yamlValue(value, 2)
      return renderedValue.startsWith("\n") ? `${key}:${renderedValue}` : `${key}: ${renderedValue}`
    })
    .join("\n")
  return `---\n${rendered}\n---`
}

function yamlValue(value: unknown, indent: number): string {
  const pad = " ".repeat(indent)
  if (value === null || value === undefined) return "null"
  if (typeof value === "number" || typeof value === "boolean") return String(value)
  if (typeof value === "string") return yamlString(value)
  if (Array.isArray(value)) {
    if (!value.length) return "[]"
    return `[${value.map((item) => (typeof item === "object" ? yamlString(JSON.stringify(item)) : yamlValue(item, 0))).join(", ")}]`
  }
  if (typeof value === "object") {
    const entries = Object.entries(value as Record<string, unknown>).filter(([, item]) => item !== undefined)
    if (!entries.length) return "{}"
    return `\n${entries
      .map(([key, item]) => {
        const rendered = yamlValue(item, indent + 2)
        return `${pad}${key}:${rendered.startsWith("\n") ? "" : " "}${rendered}`
      })
      .join("\n")}`
  }
  return yamlString(String(value))
}

const PLAIN = /^[A-Za-z0-9][A-Za-z0-9 _.@/+~-]*$/
const RESERVED = /^(?:true|false|null|yes|no|on|off|~)$/i
const NUMERIC = /^-?\d+(?:\.\d+)?$/

function yamlString(value: string): string {
  if (PLAIN.test(value) && !RESERVED.test(value) && !NUMERIC.test(value)) return value
  return JSON.stringify(value)
}

/**
 * A parser for the subset this module writes: nested maps, plain and JSON-quoted scalars, and
 * flow sequences of scalars. A note edited by hand may carry more YAML than that, which is why
 * the caller treats every field as optional and never trusts a value it cannot read.
 */
function parseYaml(source: string): Record<string, unknown> {
  const root: Record<string, unknown> = {}
  const stack: Array<{ indent: number; node: Record<string, unknown> }> = [{ indent: -1, node: root }]
  for (const rawLine of source.split(/\r?\n/)) {
    if (!rawLine.trim() || rawLine.trim().startsWith("#")) continue
    const indent = rawLine.length - rawLine.trimStart().length
    const line = rawLine.trim()
    const separator = line.indexOf(":")
    if (separator === -1) continue
    const key = line.slice(0, separator).trim()
    const rest = line.slice(separator + 1).trim()
    while (stack.length > 1 && indent <= stack[stack.length - 1].indent) stack.pop()
    const parent = stack[stack.length - 1].node
    if (!rest) {
      const child: Record<string, unknown> = {}
      parent[key] = child
      stack.push({ indent, node: child })
      continue
    }
    parent[key] = parseScalar(rest)
  }
  return root
}

function parseScalar(raw: string): unknown {
  const value = raw.trim()
  if (!value || value === "~" || value === "null") return null
  if (value === "true") return true
  if (value === "false") return false
  if (value === "[]") return []
  if (value.startsWith("[")) return parseFlowSequence(value)
  if (value.startsWith('"')) {
    try {
      return JSON.parse(value)
    } catch {
      return value
    }
  }
  if (NUMERIC.test(value)) return Number(value)
  return value
}

function parseFlowSequence(value: string): unknown[] {
  const inner = value.slice(1, value.endsWith("]") ? -1 : undefined)
  const items: string[] = []
  let current = ""
  let quoted = false
  for (let index = 0; index < inner.length; index += 1) {
    const character = inner[index]
    if (character === '"' && inner[index - 1] !== "\\") quoted = !quoted
    if (character === "," && !quoted) {
      items.push(current)
      current = ""
      continue
    }
    current += character
  }
  if (current.trim()) items.push(current)
  return items.map((item) => parseScalar(item.trim()))
}
