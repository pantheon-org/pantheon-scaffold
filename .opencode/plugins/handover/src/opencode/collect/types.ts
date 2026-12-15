import type { HandoverFacts, HandoverSession } from "../../core/types"

export interface CollectedHandover {
  session: HandoverSession
  facts: HandoverFacts
  messages: number
}
