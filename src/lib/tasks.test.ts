import { describe, expect, it } from "vitest";
import type { Task } from "../types";
import {
  MAX_AGENT_NAME, MAX_SUBTASKS,
  MAX_SUBTASK_TEXT,
  MAX_TASK_TEXT,
  addSubtask,
  addTask,
  applyCommands,
  editSubtask,
  moveTo,
  moveToToday,
  removeSubtask,
  removeTask,
  reorderSubtasks,
  setNote,
  setStatus,
  setSubtaskStatus,
  stepStatus,
  subtaskProgress,
  toggleSubtask,
} from "./tasks";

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

const withSubs = (over: Partial<Task>, done: boolean[]): Task =>
  task({
    ...over,
    subtasks: done.map((d, i) => ({ id: `s${i + 1}`, text: `passo ${i + 1}`, done: d, order: i + 1 })),
  });

describe("subtarefas: edição", () => {
  it("adiciona no fim com ordem crescente", () => {
    let tasks = addSubtask([task({})], "x", "a", "s1");
    tasks = addSubtask(tasks, "x", "b", "s2");
    expect(tasks[0].subtasks).toEqual([
      { id: "s1", text: "a", done: false, order: 1 },
      { id: "s2", text: "b", done: false, order: 2 },
    ]);
  });

  it("aceita até 12 subtarefas e ignora a 13ª", () => {
    let tasks = [task({})];
    for (let i = 0; i < MAX_SUBTASKS + 1; i++) tasks = addSubtask(tasks, "x", `p${i}`, `s${i}`);
    expect(tasks[0].subtasks).toHaveLength(MAX_SUBTASKS);
  });

  it("edita o texto", () => {
    const [t] = editSubtask([withSubs({}, [false])], "x", "s1", "novo");
    expect(t.subtasks?.[0].text).toBe("novo");
  });

  it("remover a última apaga o campo", () => {
    const [t] = removeSubtask([withSubs({}, [false])], "x", "s1", TODAY);
    expect(t).not.toHaveProperty("subtasks");
  });

  it("reordena", () => {
    const [t] = reorderSubtasks([withSubs({}, [false, false, false])], "x", ["s3", "s1", "s2"]);
    expect(t.subtasks?.map((s) => s.id)).toEqual(["s3", "s1", "s2"]);
  });

  it("calcula o progresso a partir das subtarefas", () => {
    expect(subtaskProgress(withSubs({}, [true, false, false]))).toEqual({ done: 1, total: 3 });
    expect(subtaskProgress(task({}))).toBeNull();
  });
});

describe("subtarefas: regras de status", () => {
  it("1. concluir a última aberta conclui a mãe", () => {
    const [t] = toggleSubtask([withSubs({ status: "doing" }, [true, false])], "x", "s2", TODAY, NOW);
    expect(t).toMatchObject({ status: "done", completedAt: NOW });
  });

  it("1. concluir uma que não é a última não conclui a mãe", () => {
    const [t] = toggleSubtask([withSubs({}, [false, false])], "x", "s1", TODAY, NOW);
    expect(t.status).toBe("todo");
  });

  it("2. desmarcar numa mãe concluída volta para fazendo", () => {
    const [t] = toggleSubtask([withSubs({ status: "done", completedAt: NOW }, [true, true])], "x", "s1", TODAY, NOW);
    expect(t.status).toBe("doing");
    expect(t.completedAt).toBeUndefined();
  });

  it("3. concluir a mãe conclui todas as subtarefas", () => {
    const [t] = setStatus([withSubs({}, [false, true])], "x", "done", TODAY, NOW);
    expect(t.subtasks?.every((s) => s.done)).toBe(true);
  });

  it.each(["todo", "doing"] as const)("4. reabrir a mãe (done → %s) reabre as subtarefas", (status) => {
    const [t] = setStatus([withSubs({ status: "done", completedAt: NOW }, [true, true])], "x", status, TODAY, NOW);
    expect(t.subtasks?.some((s) => s.done)).toBe(false);
  });

  it("5. adicionar numa mãe concluída volta para fazendo", () => {
    const [t] = addSubtask([withSubs({ status: "done", completedAt: NOW }, [true])], "x", "mais", "s9");
    expect(t.status).toBe("doing");
    expect(t.completedAt).toBeUndefined();
  });

  it("6. todo ↔ doing não mexe nas subtarefas", () => {
    const before = withSubs({}, [true, false]);
    const [t] = setStatus([before], "x", "doing", TODAY, NOW);
    expect(t.subtasks).toEqual(before.subtasks);
    const [back] = setStatus([t], "x", "todo", TODAY, NOW);
    expect(back.subtasks).toEqual(before.subtasks);
  });

  it("7. em tarefa de amanhã não dá para concluir subtarefa", () => {
    const before = [withSubs({ date: TOMORROW }, [false])];
    expect(toggleSubtask(before, "x", "s1", TODAY, NOW)).toEqual(before);
    expect(setStatus(before, "x", "done", TODAY, NOW)).toEqual(before);
  });

  it("7. em tarefa de amanhã dá para criar, editar, reordenar e apagar", () => {
    let tasks = addSubtask([withSubs({ date: TOMORROW }, [false])], "x", "b", "s2");
    tasks = editSubtask(tasks, "x", "s2", "c");
    tasks = reorderSubtasks(tasks, "x", ["s2", "s1"]);
    tasks = removeSubtask(tasks, "x", "s1", TODAY);
    expect(tasks[0].subtasks).toEqual([{ id: "s2", text: "c", done: false, order: 0 }]);
  });

  it("apagar a única aberta conclui a mãe", () => {
    const [t] = removeSubtask([withSubs({ status: "doing" }, [true, true, false])], "x", "s3", TODAY, NOW);
    expect(t).toMatchObject({ status: "done", completedAt: NOW });
  });

  it("apagar uma aberta com outras abertas não conclui a mãe", () => {
    const [t] = removeSubtask([withSubs({}, [true, false, false])], "x", "s3", TODAY, NOW);
    expect(t.status).toBe("todo");
  });

  it("apagar a última subtarefa não conclui a mãe", () => {
    const [t] = removeSubtask([withSubs({}, [false])], "x", "s1", TODAY, NOW);
    expect(t.status).toBe("todo");
  });

  it("em tarefa de amanhã apagar a aberta não conclui a mãe", () => {
    const [t] = removeSubtask([withSubs({ date: TOMORROW }, [true, false])], "x", "s2", TODAY, NOW);
    expect(t.status).toBe("todo");
  });

  it("8. trazer para hoje leva as subtarefas e o progresso", () => {
    const before = withSubs({ date: "2026-11-25" }, [true, false]);
    const [t] = moveToToday([before], "x", TODAY);
    expect(t.subtasks).toEqual(before.subtasks);
  });

  it("9. apagar a mãe leva as subtarefas", () => {
    expect(removeTask([withSubs({}, [false])], "x")).toEqual([]);
  });
});

describe("subtarefas: passo em andamento", () => {
  const start = (t: Task, id = "s1") => setSubtaskStatus([t], "x", id, "doing", TODAY, NOW)[0];
  const statuses = (t: Task) => t.subtasks?.map(stepStatus);

  it("lê o status de passos salvos antes do campo doing", () => {
    expect(statuses(withSubs({}, [true, false]))).toEqual(["done", "todo"]);
  });

  it("começar um passo leva a mãe de a fazer para fazendo", () => {
    const t = start(withSubs({}, [false, false]));
    expect(t.status).toBe("doing");
    expect(statuses(t)).toEqual(["doing", "todo"]);
  });

  it("concluir um passo em andamento remove o doing", () => {
    const [t] = setSubtaskStatus([start(withSubs({}, [false, false]))], "x", "s1", "done", TODAY, NOW);
    expect(t.subtasks?.[0]).toEqual({ id: "s1", text: "passo 1", done: true, order: 1 });
  });

  it("marcar pelo checkbox conclui o passo em andamento", () => {
    const [t] = toggleSubtask([start(withSubs({}, [false, false]))], "x", "s1", TODAY, NOW);
    expect(statuses(t)).toEqual(["done", "todo"]);
  });

  it("devolver o passo para a fazer não muda a mãe", () => {
    const [t] = setSubtaskStatus([start(withSubs({}, [false, false]))], "x", "s1", "todo", TODAY, NOW);
    expect(t.status).toBe("doing");
    expect(statuses(t)).toEqual(["todo", "todo"]);
  });

  it("concluir o último passo conclui a mãe", () => {
    const [t] = setSubtaskStatus([start(withSubs({}, [true, false]), "s2")], "x", "s2", "done", TODAY, NOW);
    expect(t).toMatchObject({ status: "done", completedAt: NOW });
  });

  it.each(["todo", "doing"] as const)("tirar um passo de feito (→ %s) reabre a mãe", (status) => {
    const before = withSubs({ status: "done", completedAt: NOW }, [true, true]);
    const [t] = setSubtaskStatus([before], "x", "s1", status, TODAY, NOW);
    expect(t.status).toBe("doing");
    expect(t.completedAt).toBeUndefined();
    expect(statuses(t)).toEqual([status, "done"]);
  });

  it("repetir o mesmo status não regrava completedAt", () => {
    const before = withSubs({ status: "done", completedAt: "2026-11-28T08:00:00.000Z" }, [true]);
    expect(setSubtaskStatus([before], "x", "s1", "done", TODAY, NOW)).toEqual([before]);
  });

  it("ignora passo inexistente e tarefa de amanhã", () => {
    const today = [withSubs({}, [false])];
    const tomorrow = [withSubs({ date: TOMORROW }, [false])];
    expect(setSubtaskStatus(today, "x", "nao-existe", "doing", TODAY, NOW)).toEqual(today);
    expect(setSubtaskStatus(tomorrow, "x", "s1", "doing", TODAY, NOW)).toEqual(tomorrow);
  });

  it("concluir a mãe conclui o passo em andamento", () => {
    const [t] = setStatus([start(withSubs({}, [false, false]))], "x", "done", TODAY, NOW);
    expect(statuses(t)).toEqual(["done", "done"]);
    expect(t.subtasks?.some((s) => "doing" in s)).toBe(false);
  });

  it("devolver a mãe para a fazer pausa os passos em andamento", () => {
    const [t] = setStatus([start(withSubs({}, [false, true]))], "x", "todo", TODAY, NOW);
    expect(statuses(t)).toEqual(["todo", "done"]);
  });

  it("adiar para amanhã pausa os passos em andamento e mantém os feitos", () => {
    const [t] = moveTo([start(withSubs({}, [false, true]))], "x", TOMORROW, TODAY);
    expect(t.status).toBe("todo");
    expect(statuses(t)).toEqual(["todo", "done"]);
  });

  it("trazer para hoje mantém o passo em andamento", () => {
    const late = start(withSubs({ date: "2026-11-25" }, [false, true]));
    expect(statuses(moveToToday([late], "x", TODAY)[0])).toEqual(["doing", "done"]);
  });

  it("editar e reordenar preservam o passo em andamento", () => {
    let tasks = editSubtask([start(withSubs({}, [false, false]))], "x", "s1", "novo");
    tasks = reorderSubtasks(tasks, "x", ["s2", "s1"]);
    expect(tasks[0].subtasks?.[1]).toMatchObject({ id: "s1", text: "novo", doing: true });
  });
});

describe("applyCommands com subtarefas", () => {
  it("adiciona subtarefa a tarefa existente", () => {
    const r = applyCommands([task({})], [{ type: "add_subtask", taskId: "x", text: "  passo  " }], TODAY);
    expect(r.rejected).toEqual([]);
    expect(r.tasks[0].subtasks?.[0]).toMatchObject({ text: "passo", done: false });
  });

  it("conclui subtarefa e aplica as regras de status", () => {
    const r = applyCommands([withSubs({}, [false])], [{ type: "complete_subtask", taskId: "x", subtaskId: "s1" }], TODAY);
    expect(r.applied).toHaveLength(1);
    expect(r.tasks[0].status).toBe("done");
  });

  it("valida sobre o estado acumulado do lote", () => {
    const r = applyCommands(
      [task({})],
      [
        { type: "add_subtask", taskId: "x", text: "a" },
        { type: "complete_subtask", taskId: "x", subtaskId: "nao-existe" },
      ],
      TODAY,
    );
    expect(r.applied).toHaveLength(1);
    expect(r.rejected[0].reason).toBe("subtarefa não encontrada");
  });

  it("aceita exatamente 140 caracteres", () => {
    const r = applyCommands([task({})], [{ type: "add_subtask", taskId: "x", text: "a".repeat(MAX_SUBTASK_TEXT) }], TODAY);
    expect(r.applied).toHaveLength(1);
  });

  it.each([
    [[task({})], { type: "add_subtask", taskId: "nada", text: "a" }, "tarefa não encontrada"],
    [[task({})], { type: "add_subtask", taskId: "x", text: "  " }, "texto vazio"],
    [[task({})], { type: "add_subtask", taskId: "x", text: "a".repeat(MAX_SUBTASK_TEXT + 1) }, `texto passa de ${MAX_SUBTASK_TEXT} caracteres`],
    [[withSubs({}, Array(MAX_SUBTASKS).fill(false))], { type: "add_subtask", taskId: "x", text: "a" }, `tarefa já tem ${MAX_SUBTASKS} subtarefas`],
    [[task({})], { type: "complete_subtask", taskId: "nada", subtaskId: "s1" }, "tarefa não encontrada"],
    [[withSubs({}, [false])], { type: "complete_subtask", taskId: "x", subtaskId: "s9" }, "subtarefa não encontrada"],
    [[withSubs({ date: TOMORROW }, [false])], { type: "complete_subtask", taskId: "x", subtaskId: "s1" }, "tarefa de amanhã não pode ser concluída"],
    [[withSubs({}, [true])], { type: "complete_subtask", taskId: "x", subtaskId: "s1" }, "subtarefa já concluída"],
    [[task({})], { type: "add_subtask" }, "tarefa não encontrada"],
  ])("recusa %#: %j", (tasks, cmd, reason) => {
    const r = applyCommands(tasks, [cmd], TODAY);
    expect(r.tasks).toEqual(tasks);
    expect(r.rejected).toEqual([{ cmd, reason }]);
  });
});

describe("applyCommands: complete_task e move_task", () => {
  it("conclui uma tarefa de hoje e os passos dela", () => {
    const sub = { id: "s1", text: "p", done: false, order: 1 };
    const r = applyCommands([task({ subtasks: [sub] })], [{ type: "complete_task", taskId: "x" }], TODAY);
    expect(r.applied).toHaveLength(1);
    expect(r.tasks[0].status).toBe("done");
    expect(r.tasks[0].subtasks?.[0].done).toBe(true);
  });

  it.each([
    ["tarefa não encontrada", [task({})], { type: "complete_task", taskId: "nada" }],
    ["tarefa de amanhã não pode ser concluída", [task({ date: TOMORROW })], { type: "complete_task", taskId: "x" }],
    ["tarefa já concluída", [task({ status: "done" })], { type: "complete_task", taskId: "x" }],
  ])("recusa complete_task: %s", (reason, tasks, cmd) => {
    const r = applyCommands(tasks, [cmd], TODAY);
    expect(r.tasks).toEqual(tasks);
    expect(r.rejected).toEqual([{ cmd, reason }]);
  });

  it("move de hoje para amanhã no fim da lista e volta de fazendo para a fazer", () => {
    const tasks = [task({ status: "doing" }), task({ id: "y", date: TOMORROW, order: 4 })];
    const r = applyCommands(tasks, [{ type: "move_task", taskId: "x", date: TOMORROW }], TODAY);
    expect(r.tasks[0]).toMatchObject({ date: TOMORROW, order: 5, status: "todo" });
  });

  it("move de amanhã para hoje", () => {
    const r = applyCommands([task({ date: TOMORROW })], [{ type: "move_task", taskId: "x", date: TODAY }], TODAY);
    expect(r.tasks[0].date).toBe(TODAY);
  });

  it.each([
    ["tarefa não encontrada", [task({})], { type: "move_task", taskId: "nada", date: TOMORROW }],
    ["data precisa ser hoje ou amanhã", [task({})], { type: "move_task", taskId: "x", date: "2026-12-25" }],
    ["tarefa já está nesse dia", [task({})], { type: "move_task", taskId: "x", date: TODAY }],
    ["tarefa concluída não pode ir para amanhã", [task({ status: "done" })], { type: "move_task", taskId: "x", date: TOMORROW }],
  ])("recusa move_task: %s", (reason, tasks, cmd) => {
    const r = applyCommands(tasks, [cmd], TODAY);
    expect(r.tasks).toEqual(tasks);
    expect(r.rejected).toEqual([{ cmd, reason }]);
  });
});

describe("applyCommands: levar pendências para amanhã em lote", () => {
  it("move várias tarefas, preserva passos, volta doing para todo e recusa concluída", () => {
    const tasks = [
      withSubs({ id: "a", status: "doing", order: 1 }, [true, false]),
      task({ id: "b", order: 2 }),
      task({ id: "c", status: "done", order: 3 }),
      task({ id: "d", date: TOMORROW, order: 1 }),
    ];
    const cmds = ["a", "b", "c"].map((taskId) => ({ type: "move_task", taskId, date: TOMORROW }));
    const r = applyCommands(tasks, cmds, TODAY);

    expect(r.applied.map((c) => c.type === "move_task" && c.taskId)).toEqual(["a", "b"]);
    expect(r.rejected).toEqual([{ cmd: cmds[2], reason: "tarefa concluída não pode ir para amanhã" }]);
    const byId = Object.fromEntries(r.tasks.map((t) => [t.id, t]));
    expect(byId.a.date).toBe(TOMORROW);
    expect(byId.a.status).toBe("todo");
    expect(byId.a.subtasks?.map((s) => s.done)).toEqual([true, false]);
    expect(byId.b.date).toBe(TOMORROW);
    expect(byId.c.date).toBe(TODAY);
    expect(new Set([byId.a.order, byId.b.order, byId.d.order]).size).toBe(3);
  });
});

describe("contagem de adiamentos", () => {
  it("soma 1 quando a tarefa vai para uma data posterior", () => {
    let tasks = [task({ date: "2026-11-26" })];
    tasks = moveToToday(tasks, "x", TODAY);
    expect(tasks[0].postponed).toBe(1);
    tasks = applyCommands(tasks, [{ type: "move_task", taskId: "x", date: TOMORROW }], TODAY).tasks;
    expect(tasks[0].postponed).toBe(2);
  });

  it("não soma quando a tarefa volta de amanhã para hoje", () => {
    const tasks = applyCommands([task({ date: TOMORROW })], [{ type: "move_task", taskId: "x", date: TODAY }], TODAY).tasks;
    expect(tasks[0].postponed).toBeUndefined();
  });
});

describe("applyCommands: status, ids e origem", () => {
  const OLD = "2026-11-28T08:00:00.000Z";
  const taskTo = (status: unknown, taskId = "x") => ({ type: "set_task_status", taskId, status });
  const stepTo = (status: unknown, subtaskId = "s1") => ({ type: "set_subtask_status", taskId: "x", subtaskId, status });

  it("set_task_status coloca em andamento, conclui com os passos e reabre", () => {
    const doing = applyCommands([withSubs({}, [false, true])], [taskTo("doing")], TODAY).tasks;
    expect(doing[0].status).toBe("doing");
    const done = applyCommands(doing, [taskTo("done")], TODAY).tasks;
    expect(done[0].status).toBe("done");
    expect(done[0].completedAt).toBeDefined();
    expect(done[0].subtasks?.map(stepStatus)).toEqual(["done", "done"]);
    const open = applyCommands(done, [taskTo("todo")], TODAY).tasks;
    expect(open[0].completedAt).toBeUndefined();
    expect(open[0].subtasks?.map(stepStatus)).toEqual(["todo", "todo"]);
  });

  it("set_subtask_status segue as regras do quadro de passos", () => {
    const r = applyCommands([withSubs({}, [false, false])], [stepTo("doing")], TODAY);
    expect(r.tasks[0].status).toBe("doing");
    expect(r.tasks[0].subtasks?.map(stepStatus)).toEqual(["doing", "todo"]);
    const end = applyCommands(r.tasks, [stepTo("done"), stepTo("done", "s2")], TODAY);
    expect(end.tasks[0].status).toBe("done");
  });

  it("repetir o status atual conta como aplicado e não muda nada", () => {
    const before = [withSubs({ status: "done", completedAt: OLD }, [true])];
    const r = applyCommands(before, [taskTo("done"), stepTo("done")], TODAY);
    expect(r.rejected).toEqual([]);
    expect(r.applied).toHaveLength(2);
    expect(r.tasks).toEqual(before);
  });

  it.each([
    [[task({})], taskTo("doing", "nada"), "tarefa não encontrada"],
    [[task({})], taskTo("feito"), "status precisa ser todo, doing ou done"],
    [[task({})], taskTo(undefined), "status precisa ser todo, doing ou done"],
    [[task({ date: TOMORROW })], taskTo("doing"), "tarefa de amanhã não pode mudar de status"],
    [[withSubs({}, [false])], stepTo("doing", "s9"), "subtarefa não encontrada"],
    [[withSubs({}, [false])], stepTo("x"), "status precisa ser todo, doing ou done"],
    [[withSubs({ date: TOMORROW }, [false])], stepTo("done"), "tarefa de amanhã não pode mudar de status"],
  ])("recusa status %#: %j", (tasks, cmd, reason) => {
    const r = applyCommands(tasks, [cmd], TODAY);
    expect(r.applied).toEqual([]);
    expect(r.tasks).toEqual(tasks);
    expect(r.rejected).toEqual([{ cmd, reason }]);
  });

  it("devolve os ids criados, na ordem", () => {
    const created = applyCommands([], [{ type: "add_task", text: "viagem", date: TODAY }], TODAY);
    const { taskId } = created.applied[0];
    expect(taskId).toBe(created.tasks[0].id);
    const cmds = ["a", "b", "c"].map((text) => ({ type: "add_subtask", taskId, text }));
    const r = applyCommands(created.tasks, cmds, TODAY);
    expect(r.applied.map((c) => c.subtaskId)).toEqual(r.tasks[0].subtasks?.map((s) => s.id));
    expect(r.tasks[0].subtasks?.map((s) => s.text)).toEqual(["a", "b", "c"]);
  });

  it("um id enviado em add_task não é usado", () => {
    const r = applyCommands([task({})], [{ type: "add_task", text: "a", date: TODAY, taskId: "x" }], TODAY);
    expect(r.applied[0].taskId).not.toBe("x");
    expect(new Set(r.tasks.map((t) => t.id)).size).toBe(2);
  });

  it("grava a origem recebida", () => {
    const add = [{ type: "add_task", text: "a", date: TODAY }];
    expect(applyCommands([], add, TODAY, "mcp").tasks[0].source).toBe("mcp");
    expect(applyCommands([], add, TODAY).tasks[0].source).toBe("telegram");
  });

  it("guarda o nome do agente só em tarefas vindas por MCP", () => {
    const add = [{ type: "add_task", text: "a", date: TODAY }];
    expect(applyCommands([], add, TODAY, "mcp", " claude-code ").tasks[0].agent).toBe("claude-code");
    expect(applyCommands([], add, TODAY, "mcp", "x".repeat(200)).tasks[0].agent).toHaveLength(MAX_AGENT_NAME);
    expect(applyCommands([], add, TODAY, "mcp", "  ").tasks[0]).not.toHaveProperty("agent");
    expect(applyCommands([], add, TODAY, "telegram", "claude-code").tasks[0]).not.toHaveProperty("agent");
  });
});
