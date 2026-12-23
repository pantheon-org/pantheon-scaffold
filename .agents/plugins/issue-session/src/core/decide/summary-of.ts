/** A title without a leading `#N` (and its `:`) and without a trailing ` · PR #N`. */
export const summaryOf = (title: string | undefined): string =>
  (title ?? "")
    .replace(/\s*·\s*PR\s*#\d+\s*$/, "")
    .replace(/^\s*#\d+\s*:?\s*/, "")
    .trim()
