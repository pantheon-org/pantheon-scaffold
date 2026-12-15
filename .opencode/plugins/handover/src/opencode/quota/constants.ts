/**
 * The published RPC of `@slkiser/opencode-quota`. Only `snapshot` is called: it reads the last
 * known quota without spending a provider request, which matters precisely when the allowance is
 * nearly gone. The schema is deliberately loose: the callee validates the real shape.
 */
export const QUOTA_RPC = {
  id: "slkiser.opencode-quota",
  methods: {
    snapshot: {
      input: { type: "object", additionalProperties: false },
      output: { type: "object" },
    },
  },
  events: {},
}
