import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { DndContext, PointerSensor, closestCenter, useSensor, useSensors, type DragEndEvent } from "@dnd-kit/core";
import { SortableContext, arrayMove, useSortable, verticalListSortingStrategy } from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import type { Subtask, Task } from "../types";
import { actionKey } from "../lib/platform";
import { useTasks } from "../state/TaskContext";
import { MAX_SUBTASKS, MAX_SUBTASK_TEXT } from "../lib/tasks";
import { ChalkCheckbox } from "./Chalk";

interface Props {
  task: Task;
  completable: boolean;
  focusAdd: number;
  onClose(): void;
  onExitDown(): void;
  onExitUp(): void;
}

const focusEl = (el: Element | null | undefined) => (el as HTMLElement | null | undefined)?.focus();

export function Subtasks({ task, completable, focusAdd, onClose, onExitDown, onExitUp }: Props) {
  const { addSubtask, reorderSubtasks } = useTasks();
  const [draft, setDraft] = useState("");
  const listRef = useRef<HTMLUListElement>(null);
  const addRef = useRef<HTMLInputElement>(null);
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 6 } }));
  const subs = [...(task.subtasks ?? [])].sort((a, b) => a.order - b.order);
  const full = subs.length >= MAX_SUBTASKS;

  useEffect(() => {
    if (focusAdd) addRef.current?.focus();
  }, [focusAdd]);

  const onDragEnd = ({ active, over }: DragEndEvent) => {
    if (!over || active.id === over.id) return;
    const ids = subs.map((s) => s.id);
    reorderSubtasks(task.id, arrayMove(ids, ids.indexOf(String(active.id)), ids.indexOf(String(over.id))));
  };

  const items = () => Array.from(listRef.current?.querySelectorAll<HTMLElement>(":scope > .subtask") ?? []);

  const move = (from: HTMLElement, step: 1 | -1) => {
    const all = items();
    const i = all.indexOf(from);
    const target = all[i + step];
    if (target) target.focus();
    else if (step === 1) onExitDown();
    else onExitUp();
  };

  const create = () => {
    const text = draft.trim();
    if (!text) return;
    addSubtask(task.id, text);
    setDraft("");
  };

  return (
    <ul
      ref={listRef}
      id={`subs-${task.id}`}
      className="subtasks"
      aria-label="Passos"
      onPointerDown={(e) => e.stopPropagation()}
    >
      <DndContext sensors={sensors} collisionDetection={closestCenter} onDragEnd={onDragEnd}>
        <SortableContext items={subs.map((s) => s.id)} strategy={verticalListSortingStrategy}>
          {subs.map((s) => (
            <SubtaskItem key={s.id} taskId={task.id} sub={s} completable={completable} onMove={move} items={items} />
          ))}
        </SortableContext>
      </DndContext>
      <li className="sub-add">
        {full ? (
          <span className="sub-limit">limite de {MAX_SUBTASKS} passos</span>
        ) : (
          <>
            <span className="sub-plus" aria-hidden>
              +
            </span>
            <input
              ref={addRef}
              placeholder="adicionar passo"
              aria-label="Adicionar passo"
              maxLength={MAX_SUBTASK_TEXT}
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              onBlur={() => {
                if (!draft.trim() && subs.length === 0) onClose();
              }}
              onKeyDown={(e) => {
                e.stopPropagation();
                if (e.key === "Enter") create();
                if (e.key === "Escape") {
                  setDraft("");
                  onClose();
                }
                if (e.key === "ArrowUp" && !draft) {
                  e.preventDefault();
                  const all = items();
                  if (all.length) all[all.length - 1].focus();
                  else onExitUp();
                }
                if (e.key === "ArrowDown" && !draft) {
                  e.preventDefault();
                  onExitDown();
                }
              }}
            />
          </>
        )}
      </li>
    </ul>
  );
}

interface ItemProps {
  taskId: string;
  sub: Subtask;
  completable: boolean;
  onMove(from: HTMLElement, step: 1 | -1): void;
  items(): HTMLElement[];
}

function SubtaskItem({ taskId, sub, completable, onMove, items }: ItemProps) {
  const { editSubtask, toggleSubtask, removeSubtask } = useTasks();
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(sub.text);
  const liRef = useRef<HTMLLIElement | null>(null);
  const { setNodeRef, listeners, transform, transition, isDragging } = useSortable({ id: sub.id, disabled: editing });

  const done = completable && sub.done;
  const toggle = () => {
    if (completable) toggleSubtask(taskId, sub.id);
  };

  const save = () => {
    const text = draft.trim();
    if (text && text !== sub.text) editSubtask(taskId, sub.id, text);
    else setDraft(sub.text);
    setEditing(false);
    liRef.current?.focus();
  };
  const cancel = () => {
    setDraft(sub.text);
    setEditing(false);
    liRef.current?.focus();
  };

  const remove = () => {
    const all = items();
    const i = all.indexOf(liRef.current as HTMLElement);
    const next = all[i + 1] ?? all[i - 1];
    if (next) focusEl(next);
    else focusEl(liRef.current?.closest(".subtasks")?.querySelector("input"));
    removeSubtask(taskId, sub.id);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLLIElement>) => {
    if (e.target !== e.currentTarget) return;
    const li = e.currentTarget;
    switch (actionKey(e)) {
      case " ":
        e.preventDefault();
        e.stopPropagation();
        toggle();
        break;
      case "Delete":
        e.stopPropagation();
        remove();
        break;
      case "Enter":
      case "F2":
        e.preventDefault();
        e.stopPropagation();
        setEditing(true);
        break;
      case "ArrowDown":
        e.preventDefault();
        e.stopPropagation();
        onMove(li, 1);
        break;
      case "ArrowUp":
        e.preventDefault();
        e.stopPropagation();
        onMove(li, -1);
        break;
    }
  };

  const cls = ["subtask", done && "done", sub.doing && "doing", isDragging && "dragging"].filter(Boolean).join(" ");

  return (
    <li
      ref={(el) => {
        setNodeRef(el);
        liRef.current = el;
      }}
      className={cls}
      tabIndex={-1}
      style={{ transform: CSS.Translate.toString(transform), transition }}
      onKeyDown={onKeyDown}
      {...listeners}
    >
      {completable ? (
        <ChalkCheckbox checked={done} onToggle={toggle} />
      ) : (
        <span className="check-placeholder" aria-hidden>
          –
        </span>
      )}
      {editing ? (
        <input
          className="task-edit"
          autoFocus
          maxLength={MAX_SUBTASK_TEXT}
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={save}
          onKeyDown={(e) => {
            e.stopPropagation();
            if (e.key === "Enter") save();
            if (e.key === "Escape") cancel();
          }}
        />
      ) : (
        <span className="task-text" onClick={() => setEditing(true)}>
          {sub.text}
        </span>
      )}
      <button className="sub-remove" tabIndex={-1} aria-label="Apagar passo" title="Apagar passo" onClick={remove}>
        ×
      </button>
    </li>
  );
}
