import type { HandoverFacts } from "../../core/types"
import { redactSecrets } from "../../core/redact"

export const redactFacts = (facts: HandoverFacts): HandoverFacts => {
  return {
    mission: redactSecrets(facts.mission ?? "") || undefined,
    state: redactSecrets(facts.state ?? "") || undefined,
    nextSteps: facts.nextSteps?.map((step) => redactSecrets(step)),
    files: facts.files,
    commands: facts.commands?.map((command) => redactSecrets(command)),
    questions: facts.questions?.map((question) => redactSecrets(question)),
  }
}
