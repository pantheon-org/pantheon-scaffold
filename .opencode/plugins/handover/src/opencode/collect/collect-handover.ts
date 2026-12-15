/**
 * Turn a live session into the facts a handover records.
 *
 * The note is written without a model call: at the point it matters, the allowance is nearly
 * spent, and a summary would cost the very tokens the note exists to save. So the collection is
 * mechanical — the first request, the last exchange, the recorded todos, the files a tool
 * changed, the commands that ran — and the transcript stays the full record.
 */
import type { HandoverOptions } from "../config"
import type { PluginContext, SessionInfoLike } from "../types"
import { redactSecrets } from "../../core/redact"
import { factsFrom } from "./facts-from"
import { isBusy } from "./is-busy"
import { localPaths } from "./local-paths"
import { readMessages } from "./read-messages"
import { redactFacts } from "./redact-facts"
import { sessionHeader } from "./session-header"
import type { CollectedHandover } from "./types"
import { withRunningNote } from "./with-running-note"

export const collectHandover = async (
  ctx: PluginContext,
  session: SessionInfoLike,
  options: HandoverOptions,
  now: number = Date.now(),
): Promise<CollectedHandover> => {
  const messages = await readMessages(ctx, session.id)
  const facts = factsFrom(messages, options)
  const factsWithSession = {
    ...facts,
    state: withRunningNote(facts.state, isBusy(session, now, options.busyMaxAgeMs)),
  }
  const sessionInfo = await sessionHeader(ctx, session)
  if (options.redact && sessionInfo.title) sessionInfo.title = redactSecrets(sessionInfo.title)
  factsWithSession.files = localPaths(factsWithSession.files, sessionInfo.directory)
  return {
    session: sessionInfo,
    facts: options.redact ? redactFacts(factsWithSession) : factsWithSession,
    messages: messages.length,
  }
}
