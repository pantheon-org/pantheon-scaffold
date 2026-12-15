export const booleanOption = (value: unknown, fallback: boolean): boolean => {
  return typeof value === "boolean" ? value : fallback
}
