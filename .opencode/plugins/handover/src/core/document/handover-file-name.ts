import type { HandoverMeta } from "../types"
import { fileStamp } from "./file-stamp"
import { oneLine } from "./one-line"

/** A file name that sorts by age and stays readable: `20261214T025300Z-fix-doctor-verdict.md`. */
export const handoverFileName = (meta: HandoverMeta, maxSlug = 48): string => {
  const base = oneLine(meta.session.title) || meta.session.id
  const slug = base
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, maxSlug)
    .replace(/-+$/, "")
  return `${fileStamp(meta.created)}-${slug || "session"}.md`
}
