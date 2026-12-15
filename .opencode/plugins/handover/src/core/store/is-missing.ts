export const isMissing = (error: unknown): boolean => {
  return typeof error === "object" && error !== null && (error as { code?: string }).code === "ENOENT"
}
