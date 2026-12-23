const SEPARATORS = new Set([";", "|", "&", "\n"])

/**
 * Splits a shell command into the simple commands it runs, on `&&`, `||`, `;`, `|`, `&` and
 * newlines, leaving quoted and escaped separators alone. It does not expand anything: a command
 * built at run time (a variable, `eval`, a script) is out of its reach.
 */
export const splitSegments = (command: string): string[] => {
  const segments: string[] = []
  let current = ""
  let quote: "'" | '"' | undefined
  for (let i = 0; i < command.length; i += 1) {
    const char = command.charAt(i)
    if (char === "\\" && quote !== "'") {
      current += char + command.charAt(i + 1)
      i += 1
    } else if (quote) {
      if (char === quote) quote = undefined
      current += char
    } else if (char === "'" || char === '"') {
      quote = char
      current += char
    } else if (SEPARATORS.has(char)) {
      segments.push(current)
      current = ""
    } else {
      current += char
    }
  }
  segments.push(current)
  return segments.map((segment) => segment.trim()).filter((segment) => segment !== "")
}
