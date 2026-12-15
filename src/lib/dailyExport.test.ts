import { describe, expect, it } from "vitest";
import type { Task } from "../types";
import { DEFAULT_CONFIG, type AgentConfig, type EditableConfig } from "./config";
import { EXPORT_ERROR, exportNow, exportPending, type ExportDeps } from "./dailyExport";

const task = (id: string, date: string): Task => ({
  id,
  text: id,
  date,
  status: "todo",
  order: 1,
  createdAt: "2026-12-14T12:00:00.000Z",
});

function setup(config: Partial<AgentConfig>, failOn?: string) {
  let current: AgentConfig = { ...DEFAULT_CONFIG, exportEnabled: true, exportDir: "C:/dias", ...config };
  const files = new Map<string, string>();
  const writes: string[] = [];
  const deps: ExportDeps = {
    load: async () => current,
    save: async (patch: Partial<EditableConfig>) => {
      current = { ...current, ...patch };
    },
    writer: {
      write: async (dir, name, content) => {
        if (name === failOn) throw new Error("sem permissão");
        writes.push(name);
        files.set(`${dir}/${name}`, content);
      },
    },
  };
  return { deps, files, writes, config: () => current };
}

const today = "2026-12-15";
const tasks = [task("a", "2026-12-12"), task("b", "2026-12-14"), task("c", "2026-12-15")];

describe("exportPending", () => {
  it("grava os dias que faltam e guarda ontem como último", async () => {
    const s = setup({ exportLastDate: "2026-12-11" });
    await exportPending(tasks, today, s.deps);
    expect(s.writes).toEqual(["2026-12-12.md", "2026-12-14.md"]);
    expect(s.config().exportLastDate).toBe("2026-12-14");
  });

  it("rodar de novo não grava nada repetido", async () => {
    const s = setup({});
    await exportPending(tasks, today, s.deps);
    await exportPending(tasks, today, s.deps);
    expect(s.writes).toEqual(["2026-12-12.md", "2026-12-14.md"]);
  });

  it("desligada, sem pasta ou pausada, não grava", async () => {
    for (const config of [{ exportEnabled: false }, { exportDir: null }, { exportError: EXPORT_ERROR }]) {
      const s = setup(config);
      await exportPending(tasks, today, s.deps);
      expect(s.writes).toEqual([]);
    }
  });

  it("falha pausa a exportação e guarda o último dia que deu certo", async () => {
    const s = setup({}, "2026-12-14.md");
    await exportPending(tasks, today, s.deps);
    expect(s.config().exportError).toBe(EXPORT_ERROR);
    expect(s.config().exportLastDate).toBe("2026-12-12");
  });
});

describe("exportNow", () => {
  it("sobrescreve o arquivo de hoje sem duplicar", async () => {
    const s = setup({ exportLastDate: "2026-12-14" });
    expect(await exportNow(tasks, today, s.deps)).toBe("exported");
    const first = s.files.get("C:/dias/2026-12-15.md");
    const changed = tasks.map((t) => (t.id === "c" ? { ...t, status: "done" as const } : t));
    expect(await exportNow(changed, today, s.deps)).toBe("exported");
    expect(s.files.size).toBe(1);
    expect(s.files.get("C:/dias/2026-12-15.md")).not.toBe(first);
    expect(s.files.get("C:/dias/2026-12-15.md")).toContain("done: 1");
  });

  it("retoma a exportação pausada e recupera os dias que faltavam", async () => {
    const s = setup({ exportError: EXPORT_ERROR, exportLastDate: "2026-12-11" });
    expect(await exportNow(tasks, today, s.deps)).toBe("exported");
    expect(s.config().exportError).toBeNull();
    expect(s.writes).toEqual(["2026-12-12.md", "2026-12-14.md", "2026-12-15.md"]);
  });

  it("hoje sem tarefas e sem pasta", async () => {
    expect(await exportNow([task("a", "2026-12-14")], today, setup({ exportLastDate: "2026-12-14" }).deps)).toBe("empty");
    expect(await exportNow(tasks, today, setup({ exportDir: null }).deps)).toBe("no-folder");
  });

  it("falha ao gravar hoje pausa e avisa", async () => {
    const s = setup({ exportLastDate: "2026-12-14" }, "2026-12-15.md");
    expect(await exportNow(tasks, today, s.deps)).toBe("failed");
    expect(s.config().exportError).toBe(EXPORT_ERROR);
  });
});
