import { load, type Store } from "@tauri-apps/plugin-store";
import { invoke } from "@tauri-apps/api/core";
import { PLATFORM } from "./platform";

export type AiProvider = "openrouter" | "ollama";
export type SttProvider = "groq" | "openai" | "custom";

export interface AgentConfig {
  chatId: string | null;
  agentEnabled: boolean;
  aiEnabled: boolean;
  aiProvider: AiProvider;
  aiModel: string;
  ritualEnabled: boolean;
  ritualTime: string;
  weeklySummary: boolean;
  weeklySummaryAi: boolean;
  voiceEnabled: boolean;
  sttProvider: SttProvider;
  sttModel: string;
  sttBaseUrl: string;
  voiceMaxSeconds: number;
  keepInTray: boolean;
  mcpEnabled: boolean;
  mcpReadOnly: boolean;
  exportEnabled: boolean;
  exportDir: string | null;
  exportLastDate: string | null;
  exportError: string | null;
}

export const DEFAULT_CONFIG: AgentConfig = {
  chatId: null,
  agentEnabled: false,
  aiEnabled: false,
  aiProvider: "openrouter",
  aiModel: "",
  ritualEnabled: false,
  ritualTime: "21:00",
  weeklySummary: true,
  weeklySummaryAi: false,
  voiceEnabled: false,
  sttProvider: "groq",
  sttModel: "whisper-large-v3-turbo",
  sttBaseUrl: "",
  voiceMaxSeconds: 60,
  keepInTray: PLATFORM !== "linux",
  mcpEnabled: false,
  mcpReadOnly: false,
  exportEnabled: false,
  exportDir: null,
  exportLastDate: null,
  exportError: null,
};

export const STT_DEFAULT_MODEL: Record<SttProvider, string> = {
  groq: "whisper-large-v3-turbo",
  openai: "gpt-4o-mini-transcribe",
  custom: "",
};

export type EditableConfig = Omit<AgentConfig, "chatId">;

let store: Promise<Store> | null = null;
const getStore = () => (store ??= load("config.json", { defaults: {}, autoSave: false }));

async function readRaw(): Promise<Record<string, unknown>> {
  const s = await getStore();
  return (await s.get<Record<string, unknown>>("agent")) ?? {};
}

async function writeRaw(raw: Record<string, unknown>): Promise<void> {
  const s = await getStore();
  await s.set("agent", raw);
  await s.save();
}

export async function loadConfig(): Promise<AgentConfig> {
  const raw = await readRaw();
  const { botToken, openrouterKey, model, ...rest } = raw;
  if (typeof botToken === "string" && botToken.trim()) await invoke("set_bot_token", { token: botToken });
  if (botToken !== undefined || openrouterKey !== undefined || model !== undefined) await writeRaw(rest);
  return { ...DEFAULT_CONFIG, ...(rest as Partial<AgentConfig>) };
}

export async function saveConfig(patch: Partial<EditableConfig>): Promise<void> {
  await writeRaw({ ...(await readRaw()), ...patch });
}

export async function unlinkChat(): Promise<void> {
  await writeRaw({ ...(await readRaw()), chatId: null });
}

export const hasBotToken = () => invoke<boolean>("has_bot_token");
export const setBotToken = (token: string) => invoke<void>("set_bot_token", { token });
export const clearBotToken = () => invoke<void>("clear_bot_token");

export const hasOpenrouterKey = () => invoke<boolean>("has_openrouter_key");
export const setOpenrouterKey = (key: string) => invoke<void>("set_openrouter_key", { key });
export const clearOpenrouterKey = () => invoke<void>("clear_openrouter_key");

export const hasSttKey = () => invoke<boolean>("has_stt_key");
export const setSttKey = (key: string) => invoke<void>("set_stt_key", { key });
export const clearSttKey = () => invoke<void>("clear_stt_key");

export interface ModelInfo {
  id: string;
  name: string;
}

export interface LlmTestResult {
  provider: string;
  model: string;
  toolCalls: { name: string; arguments: string }[];
  text: string;
}

export const listToolModels = () => invoke<ModelInfo[]>("llm_models");
export const testLlm = (message: string) => invoke<LlmTestResult>("llm_test", { message });

export interface ModelUsage {
  provider: string;
  model: string;
  tokensIn: number;
  tokensOut: number;
  cost: number | null;
}

export interface UsagePeriod {
  models: ModelUsage[];
  audioSeconds: number;
}

export interface UsageSummary {
  today: UsagePeriod;
  week: UsagePeriod;
}

export const usageSummary = () => invoke<UsageSummary>("usage_summary");

export const ritualReschedule = () => invoke<void>("ritual_reschedule");
export const ritualSendNow = () => invoke<void>("ritual_send_now");

export const mcpReload = () => invoke<void>("mcp_reload");
export const mcpExecutable = () => invoke<string>("mcp_executable");

export const exportPickFolder = () => invoke<string | null>("export_pick_folder");
