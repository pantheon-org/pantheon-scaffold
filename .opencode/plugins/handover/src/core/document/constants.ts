export const FRONT_MATTER = /^---\r?\n([\s\S]*?)\r?\n---\r?\n/

export const TIMELINE = /\n## Timeline\r?\n([\s\S]*?)(?=\n## [A-Z]|$)/

export const COMPLETION = /\n## Completion\r?\n([\s\S]*?)(?=\n## [A-Z]|$)/

export const NOT_RECORDED = "_Not recorded: the session did not carry it. Read the transcript._"

export const PLAIN = /^[A-Za-z0-9][A-Za-z0-9 _.@/+~-]*$/

export const RESERVED = /^(?:true|false|null|yes|no|on|off|~)$/i

export const NUMERIC = /^-?\d+(?:\.\d+)?$/
