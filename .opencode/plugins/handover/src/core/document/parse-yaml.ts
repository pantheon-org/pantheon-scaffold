import { parseScalar } from "./parse-scalar"

/**
 * A parser for the subset this module writes: nested maps, plain and JSON-quoted scalars, and
 * flow sequences of scalars. A note edited by hand may carry more YAML than that, which is why
 * the caller treats every field as optional and never trusts a value it cannot read.
 */
export const parseYaml = (source: string): Record<string, unknown> => {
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
