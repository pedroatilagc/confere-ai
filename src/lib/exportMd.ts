import type { JSONContent } from "@tiptap/react";
import type { Task } from "../types";
import { addDays, fromKey } from "./dates";
import { tasksOn } from "./tasks";

export const EXPORT_WINDOW = 7;

const INDENT = "    ";

const titleFormat = new Intl.DateTimeFormat("pt-BR", { weekday: "long", day: "numeric", month: "long", year: "numeric" });

export function dayTitle(date: string): string {
  const text = titleFormat.format(fromKey(date)).replace("-feira", "");
  return text.charAt(0).toUpperCase() + text.slice(1);
}

const oneLine = (text: string) => text.replace(/\s*\n\s*/g, " ").trim();

function inline(nodes: JSONContent[] = [], indent: string): string {
  return nodes
    .map((node) => {
      if (node.type === "hardBreak") return `  \n${indent}`;
      if (node.type !== "text" || !node.text) return "";
      return node.marks?.some((m) => m.type === "highlight") ? `==${node.text}==` : node.text;
    })
    .join("");
}

function list(node: JSONContent, indent: string): string[] {
  const ordered = node.type === "orderedList";
  const start = Number(node.attrs?.start ?? 1);
  return (node.content ?? []).flatMap((item, i) => {
    const marker = ordered ? `${start + i}. ` : "- ";
    const [first, ...rest] = item.content ?? [];
    const head = first?.type === "paragraph" ? inline(first.content, indent + " ".repeat(marker.length)) : "";
    const nested = (first?.type === "paragraph" ? rest : item.content ?? []).flatMap((child) =>
      child.type === "bulletList" || child.type === "orderedList" ? list(child, indent + INDENT) : [],
    );
    return [`${indent}${marker}${head}`.trimEnd(), ...nested];
  });
}

export function noteToMarkdown(doc: JSONContent | undefined): string {
  const blocks = (doc?.content ?? []).map((node) => {
    if (node.type === "paragraph") return inline(node.content, "").trim();
    if (node.type === "bulletList" || node.type === "orderedList") return list(node, "").join("\n");
    return "";
  });
  return blocks.filter(Boolean).join("\n\n");
}

const checkbox = (done: boolean, text: string, doing: boolean) =>
  `- [${done ? "x" : " "}] ${oneLine(text)}${doing ? " (fazendo)" : ""}`;

export function dayMarkdown(tasks: Task[], date: string): string {
  const day = tasksOn(tasks, date);
  const done = day.filter((t) => t.status === "done").length;
  const lines = ["---", `date: ${date}`, `done: ${done}`, `total: ${day.length}`, "---", `# ${dayTitle(date)}`, "", "## Tarefas"];

  for (const task of day) {
    lines.push(checkbox(task.status === "done", task.text, task.status === "doing"));
    const steps = [...(task.subtasks ?? [])].sort((a, b) => a.order - b.order);
    for (const step of steps) lines.push(INDENT + checkbox(step.done, step.text, !step.done && !!step.doing));
  }

  const notes = day
    .map((task) => ({ title: oneLine(task.text), body: noteToMarkdown(task.note?.doc) }))
    .filter((n) => n.body);
  if (notes.length) {
    lines.push("", "## Notas");
    notes.forEach((note, i) => lines.push(...(i ? [""] : []), `### ${note.title}`, note.body));
  }

  return lines.join("\n") + "\n";
}

export const hasTasksOn = (tasks: Task[], date: string) => tasks.some((t) => t.date === date);

export function daysToExport(tasks: Task[], today: string, lastExported: string | null): string[] {
  const days: string[] = [];
  for (let n = EXPORT_WINDOW; n >= 1; n--) {
    const day = addDays(today, -n);
    if ((!lastExported || day > lastExported) && hasTasksOn(tasks, day)) days.push(day);
  }
  return days;
}
