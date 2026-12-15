export const parseFlowSequence = (value: string, parseItem: (raw: string) => unknown): unknown[] => {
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
  return items.map((item) => parseItem(item.trim()))
}
