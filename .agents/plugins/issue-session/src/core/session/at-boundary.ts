import { writeBinding } from "../binding/write-binding"
import { bindFrom } from "../decide/bind-from"
import { wantedTitle } from "../decide/wanted-title"
import type { Binding, SessionDeps, SessionFacts } from "../types"
import { refreshPr } from "./refresh-pr"

/**
 * At a prompt or a session start: bind the session if it is not yet (branch, then a `#N` title),
 * bring its PR up to date, and work out the title it should have. `title` is `undefined` when the
 * current title is unknown, so a title the harness did not report is never overwritten.
 */
export const atBoundary = async (
  currentTitle: string | undefined,
  facts: SessionFacts,
  deps: SessionDeps,
): Promise<{ binding: Binding | undefined; notes: string[]; title: string | undefined }> => {
  const existing = facts.binding
  const start = existing ?? bindFrom(facts.branch, currentTitle, facts.types)
  if (!start) return { binding: undefined, notes: [], title: undefined }
  const { binding, notes } = await refreshPr(start, facts, deps)
  if (binding !== existing) await writeBinding(facts.bindingFile, binding)
  const title = currentTitle === undefined ? undefined : wantedTitle(binding, currentTitle, facts.branch)
  return { binding, notes, title }
}
