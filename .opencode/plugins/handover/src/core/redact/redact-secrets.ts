/**
 * Remove credentials before a transcript is written to disk.
 *
 * A handover quotes the conversation, and conversations contain keys: an export pasted into a
 * message, a token in a command, a connection string in an error. The note is gitignored, but a
 * `.context/` directory gets copied, zipped and attached, so the writer redacts what it can see
 * and says that it did.
 */
import { PATTERNS } from "./constants"

export const redactSecrets = (text: string): string => {
  let result = text
  for (const [pattern, replacement] of PATTERNS) result = result.replace(pattern, replacement)
  return result
}
