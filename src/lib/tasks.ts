import type { JSONContent } from "@tiptap/react";
import { NOTE_LIMIT, type AgentCommand, type AppliedCommand, type Source, type Status, type Subtask, type Task } from "../types";
import { addDays } from "./dates";

export const MAX_TASK_TEXT = 280;
export const MAX_SUBTASKS = 12;
export const MAX_SUBTASK_TEXT = 140;
export const MAX_AGENT_NAME = 64;

const nowIso = () => new Date().toISOString();

export const tasksOn = (tasks: Task[], date: string) =>
  tasks.filter((t) => t.date === date).sort((a, b) => a.order - b.order);

const nextOrder = (tasks: Task[], date: string) =>
  Math.max(0, ...tasks.filter((t) => t.date === date).map((t) => t.order)) + 1;

export interface NewTask {
  text: string;
  date: string;
  status?: Status;
  source?: Source;
  agent?: string;
}

export function addTask(tasks: Task[], input: NewTask, id: string = crypto.randomUUID(), now = nowIso()): Task[] {
  return [
    ...tasks,
    {
      id,
      text: input.text,
      date: input.date,
      status: input.status ?? "todo",
      order: nextOrder(tasks, input.date),
      createdAt: now,
      ...(input.source && input.source !== "app" ? { source: input.source } : {}),
      ...(input.source === "mcp" && input.agent?.trim() ? { agent: input.agent.trim().slice(0, MAX_AGENT_NAME) } : {}),
    },
  ];
}

export const editTask = (tasks: Task[], id: string, text: string): Task[] =>
  tasks.map((t) => (t.id === id ? { ...t, text } : t));

export const setStatus = (tasks: Task[], id: string, status: Status, today: string, now = nowIso()): Task[] =>
  tasks.map((t) => {
    if (t.id !== id || t.date > today) return t;
    const next: Task = { ...t, status, completedAt: status === "done" ? now : undefined };
    if (t.subtasks && status === "done") return withSubtasks(next, t.subtasks.map((s) => withStep(s, "done")));
    if (t.subtasks && t.status === "done") return withSubtasks(next, t.subtasks.map((s) => withStep(s, "todo")));
    return status === "todo" ? pauseSteps(next) : next;
  });

export const removeTask = (tasks: Task[], id: string): Task[] => tasks.filter((t) => t.id !== id);

const relocate = (t: Task, date: string, order: number): Task =>
  date > t.date ? { ...t, date, order, postponed: (t.postponed ?? 0) + 1 } : { ...t, date, order };

export const moveToToday = (tasks: Task[], id: string, today: string): Task[] =>
  tasks.map((t) => (t.id === id ? relocate(t, today, nextOrder(tasks, today)) : t));

export const moveTo = (tasks: Task[], id: string, date: string, today: string): Task[] =>
  tasks.map((t) => {
    if (t.id !== id) return t;
    const moved = relocate(t, date, nextOrder(tasks, date));
    if (date <= today) return moved;
    return pauseSteps(moved.status === "doing" ? { ...moved, status: "todo" } : moved);
  });

export const reorder = (tasks: Task[], ids: string[]): Task[] =>
  tasks.map((t) => (ids.includes(t.id) ? { ...t, order: ids.indexOf(t.id) } : t));

export function setNote(tasks: Task[], id: string, doc: JSONContent, text: string, now = nowIso()): Task[] {
  return tasks.map((t) => {
    if (t.id !== id) return t;
    if (!text.trim()) {
      const { note: _removed, ...rest } = t;
      return rest;
    }
    return { ...t, note: { doc, text: text.slice(0, NOTE_LIMIT), updatedAt: now } };
  });
}

function withSubtasks(task: Task, list: Subtask[]): Task {
  const { subtasks: _old, ...rest } = task;
  return list.length ? { ...rest, subtasks: list } : rest;
}

export const stepStatus = (s: Subtask): Status => (s.done ? "done" : s.doing ? "doing" : "todo");

function withStep(sub: Subtask, status: Status): Subtask {
  const { doing: _old, ...rest } = sub;
  return { ...rest, done: status === "done", ...(status === "doing" ? { doing: true } : {}) };
}

const pauseSteps = (task: Task): Task =>
  task.subtasks?.some((s) => s.doing)
    ? withSubtasks(task, task.subtasks.map((s) => (s.doing ? withStep(s, "todo") : s)))
    : task;

const updateTask = (tasks: Task[], id: string, fn: (t: Task) => Task): Task[] =>
  tasks.map((t) => (t.id === id ? fn(t) : t));

export function addSubtask(tasks: Task[], taskId: string, text: string, id: string = crypto.randomUUID()): Task[] {
  return updateTask(tasks, taskId, (t) => {
    const list = t.subtasks ?? [];
    if (list.length >= MAX_SUBTASKS) return t;
    const order = Math.max(0, ...list.map((s) => s.order)) + 1;
    const next = withSubtasks(t, [...list, { id, text, done: false, order }]);
    return t.status === "done" ? { ...next, status: "doing", completedAt: undefined } : next;
  });
}

export const editSubtask = (tasks: Task[], taskId: string, subId: string, text: string): Task[] =>
  updateTask(tasks, taskId, (t) =>
    t.subtasks ? withSubtasks(t, t.subtasks.map((s) => (s.id === subId ? { ...s, text } : s))) : t,
  );

export function setSubtaskStatus(
  tasks: Task[],
  taskId: string,
  subId: string,
  status: Status,
  today: string,
  now = nowIso(),
): Task[] {
  return updateTask(tasks, taskId, (t) => {
    const current = t.subtasks?.find((s) => s.id === subId);
    if (!t.subtasks || !current || t.date > today || stepStatus(current) === status) return t;
    const list = t.subtasks.map((s) => (s.id === subId ? withStep(s, status) : s));
    const next = withSubtasks(t, list);
    if (list.every((s) => s.done)) return { ...next, status: "done", completedAt: now };
    if (t.status === "done" || status === "doing") return { ...next, status: "doing", completedAt: undefined };
    return next;
  });
}

export function toggleSubtask(tasks: Task[], taskId: string, subId: string, today: string, now = nowIso()): Task[] {
  const sub = tasks.find((t) => t.id === taskId)?.subtasks?.find((s) => s.id === subId);
  return sub ? setSubtaskStatus(tasks, taskId, subId, sub.done ? "todo" : "done", today, now) : tasks;
}

export function removeSubtask(tasks: Task[], taskId: string, subId: string, today: string, now = nowIso()): Task[] {
  return updateTask(tasks, taskId, (t) => {
    if (!t.subtasks) return t;
    const list = t.subtasks.filter((s) => s.id !== subId);
    const next = withSubtasks(t, list);
    const allDone = list.length > 0 && list.every((s) => s.done);
    if (allDone && t.status !== "done" && t.date <= today) return { ...next, status: "done", completedAt: now };
    return next;
  });
}

export const reorderSubtasks = (tasks: Task[], taskId: string, ids: string[]): Task[] =>
  updateTask(tasks, taskId, (t) =>
    t.subtasks
      ? withSubtasks(
          t,
          t.subtasks
            .map((s) => (ids.includes(s.id) ? { ...s, order: ids.indexOf(s.id) } : s))
            .sort((a, b) => a.order - b.order),
        )
      : t,
  );

export const subtaskProgress = (task: Task) =>
  task.subtasks?.length ? { done: task.subtasks.filter((s) => s.done).length, total: task.subtasks.length } : null;

export interface Rejected {
  cmd: unknown;
  reason: string;
}

export interface ApplyResult {
  tasks: Task[];
  applied: AppliedCommand[];
  rejected: Rejected[];
}

export function applyCommands(
  tasks: Task[],
  cmds: unknown,
  today: string,
  source: Source = "telegram",
  agent?: string,
): ApplyResult {
  const tomorrow = addDays(today, 1);
  const applied: AppliedCommand[] = [];
  const rejected: Rejected[] = [];
  let next = tasks;

  if (!Array.isArray(cmds)) {
    return { tasks, applied, rejected: [{ cmd: cmds, reason: "esperava uma lista de comandos" }] };
  }

  for (const raw of cmds) {
    const reason = validate(raw, next, today, tomorrow);
    if (reason) {
      rejected.push({ cmd: raw, reason });
      continue;
    }
    const cmd = raw as AgentCommand;
    if (cmd.type === "add_task") {
      const taskId: string = crypto.randomUUID();
      next = addTask(next, { text: cmd.text.trim(), date: cmd.date, status: cmd.status ?? "todo", source, agent }, taskId);
      applied.push({ ...cmd, taskId });
      continue;
    } else if (cmd.type === "add_subtask") {
      const subtaskId: string = crypto.randomUUID();
      next = addSubtask(next, cmd.taskId, cmd.text.trim(), subtaskId);
      applied.push({ ...cmd, subtaskId });
      continue;
    } else if (cmd.type === "complete_subtask") {
      next = toggleSubtask(next, cmd.taskId, cmd.subtaskId, today);
    } else if (cmd.type === "complete_task") {
      next = setStatus(next, cmd.taskId, "done", today);
    } else if (cmd.type === "set_task_status") {
      const current = next.find((t) => t.id === cmd.taskId)?.status;
      if (current !== cmd.status) next = setStatus(next, cmd.taskId, cmd.status, today);
    } else if (cmd.type === "set_subtask_status") {
      next = setSubtaskStatus(next, cmd.taskId, cmd.subtaskId, cmd.status, today);
    } else {
      next = moveTo(next, cmd.taskId, cmd.date, today);
    }
    applied.push(cmd);
  }

  return { tasks: next, applied, rejected };
}

function validate(raw: unknown, tasks: Task[], today: string, tomorrow: string): string | null {
  if (typeof raw !== "object" || raw === null) return "comando não é um objeto";
  const c = raw as Record<string, unknown>;
  if (c.type === "add_subtask") return validateAddSubtask(c, tasks);
  if (c.type === "complete_subtask") return validateCompleteSubtask(c, tasks, today);
  if (c.type === "complete_task") return validateCompleteTask(c, tasks, today);
  if (c.type === "move_task") return validateMoveTask(c, tasks, today, tomorrow);
  if (c.type === "set_task_status" || c.type === "set_subtask_status") return validateSetStatus(c, tasks, today);
  if (c.type !== "add_task") return `tipo desconhecido: ${String(c.type)}`;
  if (typeof c.text !== "string" || !c.text.trim()) return "texto vazio";
  if (c.text.trim().length > MAX_TASK_TEXT) return `texto passa de ${MAX_TASK_TEXT} caracteres`;
  if (c.date !== today && c.date !== tomorrow) return "data precisa ser hoje ou amanhã";
  if (c.status !== undefined && c.status !== "todo" && c.status !== "doing") return "status precisa ser todo ou doing";
  if (c.status === "doing" && c.date === tomorrow) return "tarefa de amanhã não pode estar em andamento";
  return null;
}

function validateAddSubtask(c: Record<string, unknown>, tasks: Task[]): string | null {
  const task = tasks.find((t) => t.id === c.taskId);
  if (!task) return "tarefa não encontrada";
  if (typeof c.text !== "string" || !c.text.trim()) return "texto vazio";
  if (c.text.trim().length > MAX_SUBTASK_TEXT) return `texto passa de ${MAX_SUBTASK_TEXT} caracteres`;
  if ((task.subtasks?.length ?? 0) >= MAX_SUBTASKS) return `tarefa já tem ${MAX_SUBTASKS} subtarefas`;
  return null;
}

function validateCompleteSubtask(c: Record<string, unknown>, tasks: Task[], today: string): string | null {
  const task = tasks.find((t) => t.id === c.taskId);
  if (!task) return "tarefa não encontrada";
  const sub = task.subtasks?.find((s) => s.id === c.subtaskId);
  if (!sub) return "subtarefa não encontrada";
  if (task.date > today) return "tarefa de amanhã não pode ser concluída";
  if (sub.done) return "subtarefa já concluída";
  return null;
}

function validateCompleteTask(c: Record<string, unknown>, tasks: Task[], today: string): string | null {
  const task = tasks.find((t) => t.id === c.taskId);
  if (!task) return "tarefa não encontrada";
  if (task.date > today) return "tarefa de amanhã não pode ser concluída";
  if (task.status === "done") return "tarefa já concluída";
  return null;
}

function validateSetStatus(c: Record<string, unknown>, tasks: Task[], today: string): string | null {
  const task = tasks.find((t) => t.id === c.taskId);
  if (!task) return "tarefa não encontrada";
  if (c.type === "set_subtask_status" && !task.subtasks?.some((s) => s.id === c.subtaskId)) {
    return "subtarefa não encontrada";
  }
  if (c.status !== "todo" && c.status !== "doing" && c.status !== "done") return "status precisa ser todo, doing ou done";
  if (task.date > today) return "tarefa de amanhã não pode mudar de status";
  return null;
}

function validateMoveTask(c: Record<string, unknown>, tasks: Task[], today: string, tomorrow: string): string | null {
  const task = tasks.find((t) => t.id === c.taskId);
  if (!task) return "tarefa não encontrada";
  if (c.date !== today && c.date !== tomorrow) return "data precisa ser hoje ou amanhã";
  if (task.date === c.date) return "tarefa já está nesse dia";
  if (c.date === tomorrow && task.status === "done") return "tarefa concluída não pode ir para amanhã";
  return null;
}
