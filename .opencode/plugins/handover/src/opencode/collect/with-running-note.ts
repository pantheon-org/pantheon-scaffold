export const withRunningNote = (state: string | undefined, busy: boolean): string | undefined => {
  if (!busy) return state
  const note = "The session was still running when this note was taken: the last message may be incomplete."
  return state ? `${state}\n\n${note}` : note
}
