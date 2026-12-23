/** One line on stderr when the plugin lets a call through after its own failure. */
export const report = (error: unknown): void => {
  const message = error instanceof Error ? error.message : String(error)
  console.error(`issue-session: ${message}; letting the call through`)
}
