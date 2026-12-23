import type { PluginContext, SessionInfoLike, ToolDefinition } from "./types"

type Callback = (event: never) => Promise<void> | void

/** A test double for the OpenCode plugin context: records hooks, tools, updates and synthetic messages. */
export const fakeContext = (directory: string, sessions: Record<string, SessionInfoLike>) => {
  const hooks: Record<string, Callback> = {}
  const tools: ToolDefinition[] = []
  const updates: { sessionID: string; title?: string; archived?: boolean }[] = []
  const synthetic: { sessionID: string; text: string }[] = []
  const register = async (name: string, callback: Callback) => {
    hooks[name] = callback
    return { dispose: async () => {} }
  }
  const ctx: PluginContext = {
    location: { directory },
    tool: {
      hook: (name, callback) => register(`tool.${name}`, callback as Callback),
      transform: async (callback) => {
        callback({ add: (tool) => tools.push(tool) })
        return { dispose: async () => {} }
      },
    },
    session: {
      hook: (name, callback) => register(`session.${name}`, callback as Callback),
      get: async ({ sessionID }) => sessions[sessionID] ?? { id: sessionID },
      update: async (input) => {
        updates.push(input)
        const session = sessions[input.sessionID]
        if (session && input.title !== undefined) sessions[input.sessionID] = { ...session, title: input.title }
      },
      synthetic: async (input) => {
        synthetic.push(input)
      },
    },
  }
  const fire = async (name: string, event: unknown) => (hooks[name] as (event: unknown) => Promise<void>)(event)
  return { ctx, hooks, tools, updates, synthetic, fire }
}
