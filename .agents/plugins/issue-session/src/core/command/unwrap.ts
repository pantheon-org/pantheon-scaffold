const WRAPPERS = new Set(["command", "exec", "time", "nice", "sudo"])
const ASSIGNMENT = /^[A-Za-z_][A-Za-z0-9_]*=/

/**
 * Drops what runs in front of the real command: variable assignments, `env` with its options
 * (`-u NAME` takes a value), and `command`, `exec`, `time`, `nice` and `sudo`.
 */
export const unwrap = (words: readonly string[]): string[] => {
  let rest = [...words]
  for (;;) {
    const [first] = rest
    if (first === undefined) return rest
    if (ASSIGNMENT.test(first) || WRAPPERS.has(first)) {
      rest = rest.slice(1)
    } else if (first === "env") {
      rest = rest.slice(1)
      while (rest[0]?.startsWith("-")) rest = rest.slice(rest[0] === "-u" ? 2 : 1)
    } else {
      return rest
    }
  }
}
