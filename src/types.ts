import type { JSONContent } from "@tiptap/react";

export type Status = "todo" | "doing" | "done";
export type Source = "app" | "telegram" | "mcp";

export const NOTE_LIMIT = 2000;

export interface Note {
  doc: JSONContent;
  text: string;
  updatedAt: string;
}

export interface Subtask {
  id: string;
  text: string;
  done: boolean;
  doing?: true;
  order: number;
}

export interface Task {
  id: string;
  text: string;
  date: string;
  status: Status;
  order: number;
  createdAt: string;
  completedAt?: string;
  note?: Note;
  source?: Source;
  agent?: string;
  subtasks?: Subtask[];
  postponed?: number;
}

export type AgentCommand =
  | {
      type: "add_task";
      text: string;
      date: string;
      status?: "todo" | "doing";
    }
  | { type: "add_subtask"; taskId: string; text: string }
  | { type: "complete_subtask"; taskId: string; subtaskId: string }
  | { type: "complete_task"; taskId: string }
  | { type: "move_task"; taskId: string; date: string }
  | { type: "set_task_status"; taskId: string; status: Status }
  | { type: "set_subtask_status"; taskId: string; subtaskId: string; status: Status };

export type AppliedCommand = AgentCommand & { taskId: string; subtaskId?: string };

export type View = "today" | "tomorrow" | "pending" | "history" | "settings";
export type Mode = "list" | "kanban" | "notes";
