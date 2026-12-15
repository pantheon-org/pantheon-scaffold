import { yamlString } from "./yaml-string"

export const yamlValue = (value: unknown, indent: number): string => {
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
