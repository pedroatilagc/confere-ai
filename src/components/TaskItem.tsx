import { useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { useSortable } from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import type { Task } from "../types";
import { actionKey } from "../lib/platform";
import { useTasks } from "../state/TaskContext";
import { useOpenNote } from "../state/noteOpener";
import { useOpenBoard } from "../state/boardOpener";
import { ChalkCheckbox, Strike } from "./Chalk";
import { AssistantIcon, ClaudeIcon, CodexIcon, NoteIcon, TelegramIcon } from "./Icons";
import { TaskMenu } from "./TaskMenu";
import { ConfirmPopover } from "./ConfirmPopover";
import { MAX_TASK_TEXT, subtaskProgress } from "../lib/tasks";
import { Subtasks } from "./Subtasks";
import { agentInfo } from "../lib/agents";

const AGENT_ICONS = { claude: ClaudeIcon, codex: CodexIcon, other: AssistantIcon };

function AgentMark({ name }: { name?: string }) {
  const { kind, title } = agentInfo(name);
  const Icon = AGENT_ICONS[kind];
  return (
    <span className="source-mark" title={title} aria-label={title}>
      <Icon />
    </span>
  );
}

interface Props {
  task: Task;
  sortable: boolean;
  extra?: ReactNode;
  completable?: boolean;
}

const focusEl = (el: Element | null) => (el as HTMLElement | null)?.focus();

export function TaskItem({ task, sortable, extra, completable = true }: Props) {
  const { today, edit, setStatus, remove } = useTasks();
  const openBoard = useOpenBoard();
  const openNote = useOpenNote();
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(task.text);
  const [confirming, setConfirming] = useState(false);
  const [open, setOpen] = useState(false);
  const [focusAdd, setFocusAdd] = useState(0);
  const liRef = useRef<HTMLLIElement | null>(null);
  const { setNodeRef, listeners, transform, transition, isDragging } = useSortable({
    id: task.id,
    disabled: !sortable || editing || confirming,
  });

  const progress = subtaskProgress(task);
  const subCount = task.subtasks?.length ?? 0;
  const openAdd = () => {
    setOpen(true);
    setFocusAdd((n) => n + 1);
  };
  const collapse = () => {
    setOpen(false);
    setFocusAdd(0);
    liRef.current?.focus();
  };
  const exitDown = () => focusEl(liRef.current?.nextElementSibling ?? null);

  const done = completable && task.status === "done";
  const doing = completable && task.status === "doing";
  const toggle = () => {
    if (completable) setStatus(task.id, done ? "todo" : "done");
  };

  const save = () => {
    const text = draft.trim();
    if (text && text !== task.text) edit(task.id, text);
    else setDraft(task.text);
    setEditing(false);
  };
  const cancel = () => {
    setDraft(task.text);
    setEditing(false);
  };

  const doRemove = () => {
    const li = liRef.current;
    if (li) focusEl(li.nextElementSibling ?? li.previousElementSibling);
    remove(task.id);
  };
  const requestDelete = () => (task.note || subCount ? setConfirming(true) : doRemove());

  const onKeyDown = (e: KeyboardEvent<HTMLLIElement>) => {
    if (e.target !== e.currentTarget) return;
    const li = e.currentTarget;
    switch (actionKey(e)) {
      case "Delete":
        requestDelete();
        break;
      case " ":
        e.preventDefault();
        toggle();
        break;
      case "Enter":
      case "F2":
        e.preventDefault();
        setEditing(true);
        break;
      case "Tab":
        if (e.shiftKey) break;
        e.preventDefault();
        openAdd();
        break;
      case "ArrowDown": {
        e.preventDefault();
        const first = open ? li.querySelector(".subtask, .sub-add input") : null;
        focusEl(first ?? li.nextElementSibling);
        break;
      }
      case "ArrowUp": {
        e.preventDefault();
        const prev = li.previousElementSibling;
        const inner = prev?.querySelectorAll(".subtasks > .subtask");
        focusEl(inner?.length ? inner[inner.length - 1] : prev);
        break;
      }
    }
  };

  const cls = ["task", open && "open", done && "done", doing && "doing", isDragging && "dragging", confirming && "raised"]
    .filter(Boolean)
    .join(" ");

  return (
    <li
      ref={(el) => {
        setNodeRef(el);
        liRef.current = el;
      }}
      className={cls}
      tabIndex={0}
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
          maxLength={MAX_TASK_TEXT}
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
          {task.text}
          {done && <Strike seed={task.id} />}
        </span>
      )}
      {task.source === "telegram" && !editing && (
        <span className="source-mark" title="Veio do Telegram" aria-label="Veio do Telegram">
          <TelegramIcon />
        </span>
      )}
      {task.source === "mcp" && !editing && <AgentMark name={task.agent} />}
      {task.note && !editing && (
        <button className="note-ind" tabIndex={-1} onClick={() => openNote(task)} aria-label="Abrir nota" title="Abrir nota">
          <NoteIcon />
        </button>
      )}
      {progress && !editing && (
        <button
          className="sub-count"
          tabIndex={-1}
          aria-expanded={open}
          aria-controls={`subs-${task.id}`}
          aria-label={`${progress.done} de ${progress.total} passos concluídos`}
          onClick={() => {
            setFocusAdd(0);
            setOpen((o) => !o);
          }}
        >
          {open ? "▾" : "▸"} {progress.done}/{progress.total}
        </button>
      )}
      <div className="task-actions">
        {extra}
        <TaskMenu
          hasNote={!!task.note}
          onNotes={() => openNote(task)}
          onAddSubtask={openAdd}
          onBoard={subCount > 0 && task.date === today ? () => openBoard(task) : undefined}
          onDelete={requestDelete}
        />
      </div>
      {open && (
        <Subtasks
          task={task}
          completable={completable}
          focusAdd={focusAdd}
          onClose={collapse}
          onExitDown={exitDown}
          onExitUp={() => liRef.current?.focus()}
        />
      )}
      {confirming && (
        <ConfirmPopover
          message={deleteMessage(!!task.note, subCount)}
          confirmLabel="Apagar tudo"
          onConfirm={() => {
            setConfirming(false);
            doRemove();
          }}
          onCancel={() => {
            setConfirming(false);
            liRef.current?.focus();
          }}
        />
      )}
    </li>
  );
}

function deleteMessage(note: boolean, subs: number): string {
  const what = subs === 1 ? "a subtarefa" : `as ${subs} subtarefas`;
  if (note && subs) return `Apagar esta tarefa? A nota e ${what} também serão apagadas.`;
  if (note) return "Apagar esta tarefa? A nota dela também será apagada.";
  return `Apagar esta tarefa? ${subs === 1 ? "A subtarefa também será apagada." : `As ${subs} subtarefas também serão apagadas.`}`;
}
