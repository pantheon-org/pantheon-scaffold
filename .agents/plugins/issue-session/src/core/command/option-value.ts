/**
 * The value of the first of `names` in `args`, given as `--name value` or `--name=value`, or
 * `undefined` when none is there or it has no value.
 */
export const optionValue = (args: readonly string[], names: readonly string[]): string | undefined => {
  for (let i = 0; i < args.length; i += 1) {
    const arg = args[i] ?? ""
    if (names.includes(arg)) return args[i + 1]
    const name = names.find((candidate) => candidate.startsWith("--") && arg.startsWith(`${candidate}=`))
    if (name) return arg.slice(name.length + 1)
  }
  return undefined
}
