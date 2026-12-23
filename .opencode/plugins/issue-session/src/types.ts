/**
 * The OpenCode V2 plugin API this adapter uses, written out structurally from
 * `anomalyco/opencode@5b0d2b4` (`packages/plugin/src/promise/tool.ts`, `session.ts`,
 * `registration.ts`). The package depends on no runtime package, so only these members are named.
 */

/** `ctx.tool.hook("execute.before")`: throwing refuses the call. */
export interface ExecuteBefore {
  readonly tool: string
  readonly sessionID: string
  readonly input: unknown
}

/** `ctx.tool.hook("execute.after")`: `result` on a completed call. */
export interface ExecuteAfter {
  readonly tool: string
  readonly sessionID: string
  readonly input: unknown
  readonly status: "completed" | "error"
  readonly result?: unknown
}

/** `ctx.session.hook("title")`: setting `result` uses that title and skips the model request. */
export interface TitleRequest {
  readonly sessionID: string
  result?: string
}

/** `ctx.session.hook("prompt")`: runs before a prompt is admitted. */
export interface PromptEvent {
  readonly sessionID: string
}

export interface ToolHookSpec {
  readonly "execute.before": ExecuteBefore
  readonly "execute.after": ExecuteAfter
}

export interface SessionHookSpec {
  readonly title: TitleRequest
  readonly prompt: PromptEvent
}

export interface Registration {
  readonly dispose: () => Promise<void>
}

export interface SessionInfoLike {
  readonly id: string
  readonly parentID?: string
  readonly title?: string
}

export interface ToolDefinition {
  readonly name: string
  readonly description: string
  readonly input: Record<string, unknown>
  readonly execute: (input: Record<string, unknown>, context: { readonly sessionID?: string }) => Promise<{ content: string }>
}

export interface PluginContext {
  readonly location: { readonly directory: string }
  readonly tool: {
    hook<Name extends keyof ToolHookSpec>(
      name: Name,
      callback: (event: ToolHookSpec[Name]) => Promise<void> | void,
    ): Promise<Registration>
    transform(callback: (editor: { add(tool: ToolDefinition): void }) => void): Promise<Registration>
  }
  readonly session: {
    hook<Name extends keyof SessionHookSpec>(
      name: Name,
      callback: (event: SessionHookSpec[Name]) => Promise<void> | void,
    ): Promise<Registration>
    get(input: { sessionID: string }): Promise<SessionInfoLike>
    update(input: { sessionID: string; title?: string; archived?: boolean }): Promise<void>
    synthetic(input: { sessionID: string; text: string }): Promise<unknown>
  }
}
