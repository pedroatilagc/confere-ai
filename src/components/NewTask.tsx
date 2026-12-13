import { useTasks } from "../state/TaskContext";
import { MAX_TASK_TEXT } from "../lib/tasks";
import { AddLine } from "./AddLine";

export function NewTask({ date }: { date: string }) {
  const { add } = useTasks();
  return <AddLine placeholder="Adicionar tarefa" maxLength={MAX_TASK_TEXT} onAdd={(text) => add(text, date)} />;
}
