import { describe, expect, it } from "vitest";
import type { Task } from "../types";
import { migrate, purgeOld } from "./storage";

const task = (id: string, date: string): Task => ({
  id,
  text: id,
  date,
  status: "todo",
  order: 1,
  createdAt: "2026-11-28T12:00:00.000Z",
});

describe("migrate", () => {
  it("abre arquivo v1 (sem versão) mantendo as tarefas", () => {
    const tasks = [task("a", "2026-11-28")];
    expect(migrate({ tasks })).toEqual(tasks);
  });

  it("abre arquivo v2", () => {
    const tasks = [task("a", "2026-11-28")];
    expect(migrate({ version: 2, tasks })).toEqual(tasks);
  });

  it("abre arquivo v2 e mantém subtarefas no v3", () => {
    const tasks = [{ ...task("a", "2026-11-28"), subtasks: [{ id: "s1", text: "p", done: true, order: 1 }] }];
    expect(migrate({ version: 2, tasks })).toEqual(tasks);
    expect(migrate({ version: 3, tasks })).toEqual(tasks);
  });

  it("trata dados corrompidos como lista vazia", () => {
    expect(migrate({})).toEqual([]);
    expect(migrate({ version: 1, tasks: "lixo" })).toEqual([]);
  });
});

describe("purgeOld", () => {
  it("mantém os últimos 7 dias contando hoje e apaga o 8º", () => {
    const tasks = [
      task("hoje", "2026-11-28"),
      task("seis", "2026-11-22"),
      task("sete", "2026-11-21"),
      task("amanha", "2026-11-29"),
    ];
    expect(purgeOld(tasks, "2026-11-28").map((t) => t.id)).toEqual(["hoje", "seis", "amanha"]);
  });

  it("apaga junto as subtarefas da tarefa antiga", () => {
    const old = { ...task("velha", "2026-11-21"), subtasks: [{ id: "s1", text: "p", done: false, order: 1 }] };
    expect(purgeOld([old, task("hoje", "2026-11-28")], "2026-11-28").map((t) => t.id)).toEqual(["hoje"]);
  });

  it("funciona na virada de mês", () => {
    const tasks = [task("a", "2026-11-26"), task("b", "2026-11-25")];
    expect(purgeOld(tasks, "2026-12-02").map((t) => t.id)).toEqual(["a"]);
  });
});
