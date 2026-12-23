/** Splits one simple command into its words, removing quotes and keeping escaped characters. */
export const tokenize = (segment: string): string[] => {
  const words: string[] = []
  let current = ""
  let started = false
  let quote: "'" | '"' | undefined
  for (let i = 0; i < segment.length; i += 1) {
    const char = segment.charAt(i)
    if (char === "\\" && quote !== "'") {
      current += segment.charAt(i + 1)
      started = true
      i += 1
    } else if (quote) {
      if (char === quote) quote = undefined
      else current += char
    } else if (char === "'" || char === '"') {
      quote = char
      started = true
    } else if (/\s/.test(char)) {
      if (started) words.push(current)
      current = ""
      started = false
    } else {
      current += char
      started = true
    }
  }
  if (started) words.push(current)
  return words
}
