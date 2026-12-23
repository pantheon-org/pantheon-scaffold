/** Why a branch or pull request for another issue is refused, and the two ways forward. */
export const refusal = (bound: number, other: number, bindingFile: string): string =>
  [
    `issue-session: this session is bound to #${bound}, and this command works on #${other}.`,
    `One issue per session: start a new session for #${other} (hand_off_to_session, or start_session).`,
    `If #${other} blocks #${bound}, ask the user; with their yes, add ${other} to "blockers" in ${bindingFile} and run it again.`,
  ].join("\n")
