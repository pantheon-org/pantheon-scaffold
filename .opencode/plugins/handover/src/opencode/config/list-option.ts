export const listOption = (value: unknown, fallback: string[]): string[] => {
  if (Array.isArray(value)) {
    const items = value.filter((item): item is string => typeof item === "string" && Boolean(item.trim()))
    return items.map((item) => item.trim())
  }
  return fallback
}
