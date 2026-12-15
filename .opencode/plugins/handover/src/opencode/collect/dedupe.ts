export const dedupe = (values: string[]): string[] => {
  return [...new Set(values)]
}
