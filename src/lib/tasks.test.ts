import { describe, expect, it } from "vitest";
import type { Task } from "../types";
import { MAX_TASK_TEXT, addTask, applyCommands, moveToToday, removeTask, setNote, setStatus } from "./tasks";

const TODAY = "2026-11-28";
const TOMORROW = "2026-11-29";
const NOW = "2026-11-28T12:00:00.000Z";

const task = (over: Partial<Task>): Task => ({
  id: "x",
  text: "t",
  date: TODAY,
  status: "todo",
  order: 1,
  createdAt: NOW,
  ...over,
});

describe("addTask", () => {
  it("coloca a nova tarefa no fim do dia", () => {
    let tasks = addTask([], { text: "a", date: TODAY }, "1", NOW);
    tasks = addTask(tasks, { text: "b", date: TODAY }, "2", NOW);
    tasks = addTask(tasks, { text: "c", date: TOMORROW }, "3", NOW);
    expect(tasks.map((t) => [t.id, t.order])).toEqual([
      ["1", 1],
      ["2", 2],
      ["3", 1],
    ]);
    expect(tasks[0]).toMatchObject({ status: "todo", createdAt: NOW });
    expect(tasks[0].source).toBeUndefined();
  });

  it("marca a origem quando não é o app", () => {
    const [t] = addTask([], { text: "a", date: TODAY, source: "telegram" }, "1", NOW);
    expect(t.source).toBe("telegram");
  });
});

describe("setStatus", () => {
  it("conclui tarefa de hoje e grava completedAt", () => {
    const [t] = setStatus([task({})], "x", "done", TODAY, NOW);
    expect(t).toMatchObject({ status: "done", completedAt: NOW });
  });

  it("reabrir apaga completedAt", () => {
    const [t] = setStatus([task({ status: "done", completedAt: NOW })], "x", "todo", TODAY, NOW);
    expect(t.completedAt).toBeUndefined();
  });

  it("nunca conclui tarefa de data futura", () => {
    const before = [task({ date: TOMORROW })];
    expect(setStatus(before, "x", "done", TODAY, NOW)).toEqual(before);
  });
});

describe("moveToToday", () => {
  it("traz para hoje no fim da lista", () => {
    const tasks = [
      task({ id: "a", order: 1 }),
      task({ id: "b", order: 2 }),
      task({ id: "old", date: "2026-11-25", order: 1 }),
    ];
    const moved = moveToToday(tasks, "old", TODAY).find((t) => t.id === "old");
    expect(moved).toMatchObject({ date: TODAY, order: 3 });
  });
});

describe("removeTask", () => {
  it("remove a tarefa junto com a nota", () => {
    const withNote = setNote([task({ id: "a" }), task({ id: "b" })], "a", { type: "doc" }, "anotação", NOW);
    expect(withNote[0].note?.text).toBe("anotação");
    const after = removeTask(withNote, "a");
    expect(after.map((t) => t.id)).toEqual(["b"]);
    expect(after.some((t) => t.note)).toBe(false);
  });
});

describe("applyCommands", () => {
  it("aplica comando válido", () => {
    const r = applyCommands([], [{ type: "add_task", text: "  pão  ", date: TODAY }], TODAY);
    expect(r.rejected).toEqual([]);
    expect(r.applied).toHaveLength(1);
    expect(r.tasks[0]).toMatchObject({ text: "pão", date: TODAY, source: "telegram" });
  });

  it("aceita amanhã", () => {
    const r = applyCommands([], [{ type: "add_task", text: "banco", date: TOMORROW }], TODAY);
    expect(r.tasks[0].date).toBe(TOMORROW);
  });

  it("aceita exatamente 280 caracteres", () => {
    const r = applyCommands([], [{ type: "add_task", text: "a".repeat(MAX_TASK_TEXT), date: TODAY }], TODAY);
    expect(r.applied).toHaveLength(1);
  });

  it.each([
    [{ type: "add_task", text: "   ", date: TODAY }, "texto vazio"],
    [{ type: "add_task", text: "a".repeat(MAX_TASK_TEXT + 1), date: TODAY }, `texto passa de ${MAX_TASK_TEXT} caracteres`],
    [{ type: "add_task", text: "a", date: "2026-11-27" }, "data precisa ser hoje ou amanhã"],
    [{ type: "add_task", text: "a", date: "2026-11-30" }, "data precisa ser hoje ou amanhã"],
    [{ type: "add_task", text: "a", date: TOMORROW, status: "doing" }, "tarefa de amanhã não pode estar em andamento"],
    [{ type: "delete_all" }, "tipo desconhecido: delete_all"],
    [{}, "tipo desconhecido: undefined"],
    [null, "comando não é um objeto"],
    ["x", "comando não é um objeto"],
  ])("recusa %j", (cmd, reason) => {
    const r = applyCommands([], [cmd], TODAY);
    expect(r.applied).toEqual([]);
    expect(r.tasks).toEqual([]);
    expect(r.rejected).toEqual([{ cmd, reason }]);
  });

  it.each([null, "x", 42, { type: "add_task" }])("payload que não é lista (%j) não lança", (payload) => {
    const r = applyCommands([], payload as unknown, TODAY);
    expect(r.tasks).toEqual([]);
    expect(r.rejected).toEqual([{ cmd: payload, reason: "esperava uma lista de comandos" }]);
  });

  it("aplica os válidos e recusa os inválidos da mesma lista", () => {
    const r = applyCommands([], [{ type: "add_task", text: "a", date: TODAY }, {}], TODAY);
    expect(r.applied).toHaveLength(1);
    expect(r.rejected).toHaveLength(1);
  });
});
