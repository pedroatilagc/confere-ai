import type { Task } from "../types";
import { subtaskProgress } from "../lib/tasks";

export function SubCount({ task, suffix = "" }: { task: Task; suffix?: string }) {
  const p = subtaskProgress(task);
  if (!p) return null;
  return (
    <span className="sub-progress" aria-label={`${p.done} de ${p.total} passos concluídos`}>
      {p.done}/{p.total}
      {suffix}
    </span>
  );
}
