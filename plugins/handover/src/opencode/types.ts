/**
 * The OpenCode plugin API this plugin uses, written out structurally.
 *
 * The package depends on no runtime package, so a checkout needs no install to run or to test.
 * Only the members below are used; anything else is read through a cast.
 */

export interface SessionTime {
  created?: number
  updated?: number
  busy?: number
  idle?: number
  archived?: number
}

export interface SessionInfoLike {
  id: string
  parentID?: string
  title?: string
  outcome?: "succeeded" | "failed" | "interrupted"
  time?: SessionTime
  agent?: string
  model?: { providerID?: string; id?: string; variant?: string }
  location?: { directory?: string }
}

export interface SessionListLike {
  data?: SessionInfoLike[]
  cursor?: { next?: unknown }
}

export interface ToolPartState {
  status?: string
  input?: Record<string, unknown>
}

export interface MessagePart {
  type?: string
  text?: string
  name?: string
  state?: ToolPartState
}

export interface MessageLike {
  id?: string
  type?: string
  text?: string
  time?: { created?: number }
  outcome?: string
  error?: { message?: string }
  content?: MessagePart[]
}

export interface VcsInfoLike {
  branch?: { current?: string; default?: string }
  data?: { branch?: { current?: string; default?: string } }
}

export interface ToolInvocation {
  readonly sessionID?: string
  readonly agent?: string
  readonly messageID?: string
  readonly id?: string
  readonly signal?: AbortSignal
}

export interface ToolResult {
  content: string
}

export interface ToolDefinition {
  name: string
  description: string
  input: Record<string, unknown>
  options?: { namespace?: string; codemode?: boolean }
  execute: (input: Record<string, unknown>, context: ToolInvocation) => Promise<ToolResult>
}

export interface ToolEditor {
  namespace(namespace: { name: string; description: string }): void
  add(tool: ToolDefinition): void
}

export interface PluginContext {
  readonly options: Record<string, unknown>
  readonly location: { directory: string; project?: { id?: string; canonical?: string } }
  readonly app?: { version?: string }
  readonly rpc: (definition: unknown) => { snapshot(input: unknown): Promise<unknown> }
  readonly session: {
    list(input: Record<string, unknown>): Promise<SessionListLike>
    get(input: { sessionID: string }): Promise<SessionInfoLike>
    context(input: { sessionID: string }): Promise<MessageLike[]>
    synthetic(input: { sessionID: string; text: string }): Promise<unknown>
  }
  readonly storage: {
    get(key: string): Promise<unknown>
    set(key: string, value: unknown): Promise<void>
    remove(key: string): Promise<void>
  }
  readonly tool: {
    transform(callback: (editor: ToolEditor) => void): Promise<{ dispose(): Promise<void> }>
  }
  readonly command: {
    transform(callback: (editor: CommandEditor) => void): Promise<{ dispose(): Promise<void> }>
  }
  readonly vcs: {
    get(input?: Record<string, unknown>): Promise<VcsInfoLike>
  }
}

export interface CommandEditor {
  add(command: {
    name: string
    description?: string
    execute: (input: { sessionID: string }) => Promise<void>
  }): void
}
