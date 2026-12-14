export type AgentKind = "claude" | "codex" | "other";

const LABELS: Record<string, string> = {
  "claude-code": "Claude Code",
  "claude-ai": "Claude Desktop",
  "codex-mcp-client": "Codex",
};

const kindOf = (name: string): AgentKind =>
  name.startsWith("claude") ? "claude" : name.startsWith("codex") ? "codex" : "other";

export function agentInfo(name?: string): { kind: AgentKind; title: string } {
  if (!name) return { kind: "other", title: "Veio de um assistente (MCP)" };
  return { kind: kindOf(name), title: `Veio do ${LABELS[name] ?? name}` };
}
