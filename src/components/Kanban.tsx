import type { ReactNode } from "react";
import {
  DndContext,
  PointerSensor,
  useDraggable,
  useDroppable,
  useSensor,
  useSensors,
  type DragEndEvent,
} from "@dnd-kit/core";
import { CSS } from "@dnd-kit/utilities";
import type { Status, Task } from "../types";
import { useTasks } from "../state/TaskContext";
import { useOpenBoard } from "../state/boardOpener";
import { subtaskProgress } from "../lib/tasks";
import { NewTask } from "./NewTask";

export const COLUMNS: { status: Status; label: string }[] = [
  { status: "todo", label: "A fazer" },
  { status: "doing", label: "Fazendo" },
  { status: "done", label: "Feito" },
];

export function Kanban({ tasks, date }: { tasks: Task[]; date: string }) {
  const { setStatus } = useTasks();
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 4 } }));

  const onDragEnd = ({ active, over }: DragEndEvent) => {
    const task = tasks.find((t) => t.id === active.id);
    const status = over?.id as Status | undefined;
    if (task && status && task.status !== status) setStatus(task.id, status);
  };

  return (
    <>
      <DndContext sensors={sensors} onDragEnd={onDragEnd}>
        <div className="kanban">
          {COLUMNS.map((c) => {
            const list = tasks.filter((t) => t.status === c.status);
            return (
              <Column key={c.status} {...c} count={list.length}>
                {list.map((t) => (
                  <Card key={t.id} task={t} />
                ))}
              </Column>
            );
          })}
        </div>
      </DndContext>
      <NewTask date={date} />
    </>
  );
}

interface ColumnProps {
  status: Status;
  label: string;
  count: number;
  children: ReactNode;
}

export function Column({ status, label, count, children }: ColumnProps) {
  const { setNodeRef, isOver } = useDroppable({ id: status });
  return (
    <section ref={setNodeRef} className={`column col-${status}${isOver ? " over" : ""}`}>
      <h2>{label} <span className="col-count">{count}</span></h2>
      <ul>{children}</ul>
    </section>
  );
}

function Card({ task }: { task: Task }) {
  const { setNodeRef, listeners, attributes, transform, isDragging } = useDraggable({ id: task.id });
  const openBoard = useOpenBoard();
  const progress = subtaskProgress(task);
  return (
    <li
      ref={setNodeRef}
      className={`card${isDragging ? " dragging" : ""}`}
      style={{ transform: CSS.Translate.toString(transform) }}
      {...listeners}
      {...attributes}
    >
      <span className="task-text">{task.text}</span>
      {progress && (
        <button
          className="card-steps"
          title="Ver como quadro"
          aria-label={`Ver como quadro: ${progress.done} de ${progress.total} passos concluídos`}
          onPointerDown={(e) => e.stopPropagation()}
          onClick={() => openBoard(task)}
        >
          {progress.done}/{progress.total} ›
        </button>
      )}
    </li>
  );
}
