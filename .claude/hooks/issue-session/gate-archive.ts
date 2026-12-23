import { checkArchive } from "../../../.agents/plugins/issue-session/src/core/session/check-archive"
import type { SessionFacts } from "../../../.agents/plugins/issue-session/src/core/types"
import type { ClaudeDeps, HookResult } from "./types"

/** The archive gate for this session (`archive_session` with `"self"`): a refusal is exit 2 with the reasons. */
export const gateArchive = async (facts: SessionFacts, deps: ClaudeDeps): Promise<HookResult> => {
  const verdict = await checkArchive(facts, deps)
  return verdict.allow ? { exitCode: 0 } : { exitCode: 2, stderr: verdict.reason }
}
