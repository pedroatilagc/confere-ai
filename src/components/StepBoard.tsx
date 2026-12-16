import { useEffect, useRef, useState, type KeyboardEvent, type RefObject } from "react";
import { DndContext, PointerSensor, useDraggable, useSensor, useSensors, type DragEndEvent } from "@dnd-kit/core";
import { CSS } from "@dnd-kit/utilities";
import type { Status, Subtask, Task } from "../types";
import { actionKey } from "../lib/platform";
import { useTasks } from "../state/TaskContext";
import { MAX_SUBTASKS, MAX_SUBTASK_TEXT, stepStatus } from "../lib/tasks";
import { AddLine } from "./AddLine";
import { COLUMNS, Column } from "./Kanban";

export function StepBoard({ task, onClose }: { task: Task; onClose(): void }) {
  const { setSubtaskStatus, addSubtask } = useTasks();
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 4 } }));
  const dragging = useRef(false);
  const focusNext = useRef<string | null>(null);
  const subs = [...(task.subtasks ?? [])].sort((a, b) => a.order - b.order);

  useEffect(() => {
    const onKey = (e: globalThis.KeyboardEvent) => {
      const typing = e.target instanceof HTMLElement && e.target.closest("input, textarea");
      if (e.key === "Escape" && !dragging.current && !typing) onClose();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);

  const onDragEnd = ({ active, over }: DragEndEvent) => {
    dragging.current = false;
    if (over) setSubtaskStatus(task.id, String(active.id), over.id as Status);
  };

  const moveByKey = (sub: Subtask, status: Status) => {
    focusNext.current = sub.id;
    setSubtaskStatus(task.id, sub.id, status);
  };

  return (
    <>
      <DndContext
        sensors={sensors}
        onDragStart={() => {
          dragging.current = true;
        }}
        onDragCancel={() => {
          dragging.current = false;
        }}
        onDragEnd={onDragEnd}
      >
        <div className="kanban step-board">
          {COLUMNS.map((c) => {
            const list = subs.filter((s) => stepStatus(s) === c.status);
            return (
              <Column key={c.status} {...c} count={list.length}>
                {list.map((s) => (
                  <StepCard key={s.id} taskId={task.id} sub={s} focusNext={focusNext} onMove={moveByKey} />
                ))}
              </Column>
            );
          })}
        </div>
      </DndContext>
      {subs.length >= MAX_SUBTASKS ? (
        <p className="sub-limit">limite de {MAX_SUBTASKS} passos</p>
      ) : (
        <AddLine
          placeholder="Adicionar passo"
          maxLength={MAX_SUBTASK_TEXT}
          onAdd={(text) => addSubtask(task.id, text)}
        />
      )}
    </>
  );
}

interface CardProps {
  taskId: string;
  sub: Subtask;
  focusNext: RefObject<string | null>;
  onMove(sub: Subtask, status: Status): void;
}

const focusEl = (el: Element | null | undefined) => (el as HTMLElement | null | undefined)?.focus();

function StepCard({ taskId, sub, focusNext, onMove }: CardProps) {
  const { editSubtask, removeSubtask } = useTasks();
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(sub.text);
  const liRef = useRef<HTMLLIElement | null>(null);
  const refocus = useRef(false);
  const { setNodeRef, listeners, transform, isDragging } = useDraggable({ id: sub.id, disabled: editing });

  useEffect(() => {
    if (focusNext.current !== sub.id) return;
    focusNext.current = null;
    liRef.current?.focus();
  }, []);

  useEffect(() => {
    if (editing || !refocus.current) return;
    refocus.current = false;
    liRef.current?.focus();
  }, [editing]);

  const startEdit = () => {
    setDraft(sub.text);
    setEditing(true);
  };
  const save = () => {
    const text = draft.trim();
    if (text && text !== sub.text) editSubtask(taskId, sub.id, text);
    setEditing(false);
  };
  const remove = () => {
    focusEl(liRef.current?.nextElementSibling ?? liRef.current?.previousElementSibling);
    removeSubtask(taskId, sub.id);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLLIElement>) => {
    if (e.target !== e.currentTarget) return;
    const status = stepStatus(sub);
    const column = COLUMNS.findIndex((c) => c.status === status);
    switch (actionKey(e)) {
      case "ArrowLeft":
      case "ArrowRight": {
        e.preventDefault();
        const next = COLUMNS[column + (e.key === "ArrowRight" ? 1 : -1)];
        if (next) onMove(sub, next.status);
        break;
      }
      case "ArrowUp":
        e.preventDefault();
        focusEl(e.currentTarget.previousElementSibling);
        break;
      case "ArrowDown":
        e.preventDefault();
        focusEl(e.currentTarget.nextElementSibling);
        break;
      case " ":
        e.preventDefault();
        onMove(sub, status === "done" ? "todo" : "done");
        break;
      case "Enter":
      case "F2":
        e.preventDefault();
        startEdit();
        break;
      case "Delete":
        remove();
        break;
    }
  };

  const cls = ["card", "step-card", isDragging && "dragging", editing && "editing"].filter(Boolean).join(" ");

  return (
    <li
      ref={(el) => {
        setNodeRef(el);
        liRef.current = el;
      }}
      className={cls}
      tabIndex={0}
      style={{ transform: CSS.Translate.toString(transform) }}
      onKeyDown={onKeyDown}
      onDoubleClick={() => !editing && startEdit()}
      {...listeners}
    >
      {editing ? (
        <textarea
          className="step-edit"
          aria-label="Editar passo"
          autoFocus
          rows={2}
          maxLength={MAX_SUBTASK_TEXT}
          value={draft}
          onChange={(e) => setDraft(e.target.value.replace(/\n/g, " "))}
          onFocus={(e) => e.currentTarget.setSelectionRange(draft.length, draft.length)}
          onBlur={save}
          onKeyDown={(e) => {
            e.stopPropagation();
            if (e.key === "Enter") {
              e.preventDefault();
              refocus.current = true;
              save();
            }
            if (e.key === "Escape") {
              setDraft(sub.text);
              refocus.current = true;
              setEditing(false);
            }
          }}
        />
      ) : (
        <>
          <span className="task-text">{sub.text}</span>
          <button
            className="sub-remove"
            tabIndex={-1}
            aria-label="Apagar passo"
            onPointerDown={(e) => e.stopPropagation()}
            onClick={remove}
          >
            ×
          </button>
        </>
      )}
    </li>
  );
}
