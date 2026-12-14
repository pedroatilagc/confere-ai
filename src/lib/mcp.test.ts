import { describe, expect, it } from "vitest";
import { agentInfo } from "./agents";
import { claudeCodeCommand, claudeDesktopConfig } from "./mcp";

const EXE = "C:\\Users\\Ana Lima\\AppData\\Local\\ConfereAí\\confereai.exe";

describe("como conectar", () => {
  it("gera um JSON válido, com as barras do caminho escapadas", () => {
    const text = claudeDesktopConfig(EXE);
    expect(text).toContain("C:\\\\Users");
    expect(JSON.parse(text)).toEqual({ mcpServers: { confereai: { command: EXE, args: ["--mcp"] } } });
  });

  it("gera o comando com o caminho entre aspas", () => {
    expect(claudeCodeCommand(EXE)).toBe(`claude mcp add --scope user confereai "--" "${EXE}" --mcp`);
  });
});

describe("agentInfo", () => {
  it.each([
    ["claude-code", "claude", "Veio do Claude Code"],
    ["claude-ai", "claude", "Veio do Claude Desktop"],
    ["local-agent-mode-confereai", "claude", "Veio do Claude Desktop"],
    ["codex-mcp-client", "codex", "Veio do Codex"],
    ["lm-studio", "other", "Veio do lm-studio"],
    [undefined, "other", "Veio de um assistente (MCP)"],
  ])("%s", (name, kind, title) => {
    expect(agentInfo(name)).toEqual({ kind, title });
  });
});
