import { join } from "@tauri-apps/api/path";
import { writeTextFile } from "@tauri-apps/plugin-fs";
import type { Task } from "../types";
import { loadConfig, saveConfig, type AgentConfig, type EditableConfig } from "./config";
import { addDays } from "./dates";
import { dayMarkdown, daysToExport, hasTasksOn } from "./exportMd";

export const EXPORT_ERROR = "Não consegui gravar na pasta escolhida. Confira se ela existe ou escolha outra.";

export interface DayWriter {
  write(dir: string, name: string, content: string): Promise<void>;
}

export interface ExportDeps {
  load(): Promise<AgentConfig>;
  save(patch: Partial<EditableConfig>): Promise<void>;
  writer: DayWriter;
}

const fsWriter: DayWriter = {
  write: async (dir, name, content) => writeTextFile(await join(dir, name), content),
};

const defaultDeps: ExportDeps = { load: loadConfig, save: saveConfig, writer: fsWriter };

export const writeDay = (writer: DayWriter, dir: string, tasks: Task[], date: string) =>
  writer.write(dir, `${date}.md`, dayMarkdown(tasks, date));

export async function exportPending(tasks: Task[], today: string, deps: ExportDeps = defaultDeps): Promise<void> {
  const config = await deps.load();
  if (!config.exportEnabled || !config.exportDir || config.exportError) return;
  const dir = config.exportDir;
  let last = config.exportLastDate;
  try {
    for (const day of daysToExport(tasks, today, last)) {
      await writeDay(deps.writer, dir, tasks, day);
      last = day;
    }
    last = addDays(today, -1);
    await deps.save({ exportLastDate: last });
  } catch {
    await deps.save({ exportLastDate: last, exportError: EXPORT_ERROR });
  }
}

export type ExportNowResult = "exported" | "empty" | "no-folder" | "failed";

export async function exportNow(tasks: Task[], today: string, deps: ExportDeps = defaultDeps): Promise<ExportNowResult> {
  const config = await deps.load();
  if (!config.exportDir) return "no-folder";
  try {
    if (config.exportError) await deps.save({ exportError: null });
    if (config.exportEnabled) await exportPending(tasks, today, deps);
    if ((await deps.load()).exportError) return "failed";
    if (!hasTasksOn(tasks, today)) return "empty";
    await writeDay(deps.writer, config.exportDir, tasks, today);
    return "exported";
  } catch {
    await deps.save({ exportError: EXPORT_ERROR });
    return "failed";
  }
}
