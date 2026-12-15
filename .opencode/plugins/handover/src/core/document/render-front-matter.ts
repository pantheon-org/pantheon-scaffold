import type { HandoverMeta } from "../types"
import { yamlValue } from "./yaml-value"

export const renderFrontMatter = (meta: HandoverMeta): string => {
  const entries = Object.entries(meta).filter(([, value]) => value !== undefined)
  const rendered = entries
    .map(([key, value]) => {
      const renderedValue = yamlValue(value, 2)
      return renderedValue.startsWith("\n") ? `${key}:${renderedValue}` : `${key}: ${renderedValue}`
    })
    .join("\n")
  return `---\n${rendered}\n---`
}
