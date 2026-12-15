import { useLayoutEffect, useRef, useState } from "react";
import type { View } from "../types";
import { addDays } from "../lib/dates";
import { OS } from "../lib/platform";
import { useTasks } from "../state/TaskContext";
import { GearIcon } from "./Icons";

export const VIEWS: { id: View; label: string }[] = [
  { id: "today", label: "Hoje" },
  { id: "tomorrow", label: "Amanhã" },
  { id: "pending", label: "Pendentes" },
  { id: "history", label: "Histórico" },
];

interface Props {
  view: View;
  onView(v: View): void;
  onSettings(): void;
}

export function Nav({ view, onView, onSettings }: Props) {
  const { tasks, today, tomorrow } = useTasks();
  const refs = useRef<Partial<Record<View, HTMLButtonElement | null>>>({});
  const [pill, setPill] = useState({ left: 0, width: 0 });

  const oldest = addDays(today, -6);
  const counts: Partial<Record<View, number>> = {
    today: tasks.filter((t) => t.date === today && t.status !== "done").length,
    tomorrow: tasks.filter((t) => t.date === tomorrow).length,
    pending: tasks.filter((t) => t.date < today && t.date >= oldest && t.status !== "done").length,
  };

  useLayoutEffect(() => {
    const measure = () => {
      const el = refs.current[view];
      setPill(el ? { left: el.offsetLeft, width: el.offsetWidth } : (p) => ({ ...p, width: 0 }));
    };
    measure();
    window.addEventListener("resize", measure);
    return () => window.removeEventListener("resize", measure);
  }, [view, counts.today, counts.tomorrow, counts.pending]);

  return (
    <nav className="nav">
      <div className="nav-track">
        <span className="nav-pill" style={{ transform: `translateX(${pill.left}px)`, width: pill.width }} />
        {VIEWS.map((v) => (
          <button
            key={v.id}
            ref={(el) => {
              refs.current[v.id] = el;
            }}
            className={v.id === view ? "active" : ""}
            onClick={() => onView(v.id)}
          >
            {v.label}
            {!!counts[v.id] && <span className="nav-count">{counts[v.id]}</span>}
          </button>
        ))}
        <span className="nav-divider" aria-hidden />
        <button
          ref={(el) => {
            refs.current.settings = el;
          }}
          className={`nav-icon${view === "settings" ? " active" : ""}`}
          onClick={onSettings}
          aria-label="Configurações"
          title={`Configurações (${OS.mod} + ,)`}
        >
          <GearIcon />
        </button>
      </div>
    </nav>
  );
}
