import { useCallback, useEffect, useState } from "react";
import type { Mode, Task, View } from "./types";
import { Nav, VIEWS } from "./components/Nav";
import { ShortcutsHelp } from "./components/ShortcutsHelp";
import { History, Pending, Today, Tomorrow } from "./views/Views";
import { NoteOverlay } from "./views/NotesSheet";
import { hasMod } from "./lib/platform";
import { useTasks } from "./state/TaskContext";
import { NoteOpenerContext } from "./state/noteOpener";
import { BoardOpenerContext } from "./state/boardOpener";
import { useAgentInbox } from "./state/useAgentInbox";
import { useUpdate } from "./state/useUpdate";
import { Settings } from "./views/Settings";

const MODE_CYCLE: Mode[] = ["list", "kanban", "notes"];

const isTyping = (el: EventTarget | null) =>
  el instanceof HTMLElement && !!el.closest("input, textarea, [contenteditable='true']");

export default function App() {
  const { tasks, today } = useTasks();
  const [view, setView] = useState<View>("today");
  const [mode, setMode] = useState<Mode>("list");
  const [help, setHelp] = useState(false);
  const [focusId, setFocusId] = useState<string>();
  const [boardId, setBoardId] = useState<string>();
  const [overlayId, setOverlayId] = useState<string>();
  const [lastView, setLastView] = useState<View>("today");

  useAgentInbox();
  const update = useUpdate();

  const openNote = useCallback(
    (task: Task) => {
      if (task.date === today) {
        setView("today");
        setMode("notes");
        setFocusId(task.id);
      } else {
        setOverlayId(task.id);
      }
    },
    [today],
  );

  const openBoard = useCallback((task: Task) => {
    setMode("kanban");
    setBoardId(task.id);
  }, []);

  const closeBoard = useCallback(() => {
    if (!help) setBoardId(undefined);
  }, [help]);

  const changeView = (v: View) => {
    setBoardId(undefined);
    setView(v);
  };

  const openSettings = () =>
    setView((v) => {
      if (v !== "settings") setLastView(v);
      return "settings";
    });

  const changeMode = (m: Mode) => {
    setFocusId(undefined);
    setBoardId(undefined);
    setMode(m);
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (hasMod(e) && /^[1-4]$/.test(e.key)) {
        e.preventDefault();
        changeView(VIEWS[Number(e.key) - 1].id);
        return;
      }
      if (hasMod(e) && e.key === ",") {
        e.preventDefault();
        openSettings();
        return;
      }
      if (hasMod(e) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        changeView("today");
        setFocusId(undefined);
        setMode((m) => MODE_CYCLE[(MODE_CYCLE.indexOf(m) + 1) % MODE_CYCLE.length]);
        return;
      }
      if (isTyping(e.target)) return;
      if (e.key.toLowerCase() === "n" && !hasMod(e)) {
        const input = document.getElementById("new-task");
        if (input) {
          e.preventDefault();
          input.focus();
        }
      }
      if (e.key === "?") setHelp((h) => !h);
      if (e.key === "Escape") setHelp(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const pageClass =
    view === "settings" || (view === "today" && mode === "kanban") ? "page wide" : view === "today" && mode === "notes" ? "page notes" : "page";
  const overlayTask = tasks.find((t) => t.id === overlayId);

  return (
    <BoardOpenerContext.Provider value={openBoard}>
      <NoteOpenerContext.Provider value={openNote}>
        <div className="app">
          <Nav view={view} onView={changeView} onSettings={openSettings} />
          <main className={pageClass} key={view + mode + (boardId ?? "")}>
            {view === "today" && <Today mode={mode} onMode={changeMode} focusId={focusId} boardId={boardId} onCloseBoard={closeBoard} />}
            {view === "tomorrow" && <Tomorrow />}
            {view === "pending" && <Pending />}
            {view === "history" && <History />}
            {view === "settings" && <Settings onClose={() => setView(lastView)} />}
          </main>
          {update.state !== "idle" && (
            <div className="update-line">
              {update.state === "installing" ? (
                "atualizando…"
              ) : (
                <>
                  nova versão disponível ·{" "}
                  <button className="update-link" onClick={update.install} title={update.version ? `Atualizar para ${update.version}` : undefined}>
                    atualizar
                  </button>
                </>
              )}
            </div>
          )}
          <button className="corner-btn" onClick={() => setHelp(true)} aria-label="Atalhos de teclado" title="Atalhos (?)">
            ?
          </button>
          {help && <ShortcutsHelp onClose={() => setHelp(false)} />}
          {overlayTask && <NoteOverlay task={overlayTask} onClose={() => setOverlayId(undefined)} />}
        </div>
      </NoteOpenerContext.Provider>
    </BoardOpenerContext.Provider>
  );
}
