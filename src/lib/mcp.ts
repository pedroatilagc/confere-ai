export const SERVER_NAME = "confereai";

export const claudeDesktopConfig = (exe: string) =>
  JSON.stringify({ mcpServers: { [SERVER_NAME]: { command: exe, args: ["--mcp"] } } }, null, 2);

export const claudeCodeCommand = (exe: string) => `claude mcp add --scope user ${SERVER_NAME} "--" "${exe}" --mcp`;
