import { OS, PLATFORM } from "../lib/platform";

const SHORTCUTS: [string, string][] = [
  [`${OS.mod} 1–4`, "Hoje · Amanhã · Pendentes · Histórico"],
  [`${OS.mod} K`, "Alternar lista, kanban e notas"],
  [`${OS.mod} Shift H`, "Grifar texto na nota"],
  [`${OS.mod} ,`, "Configurações"],
  ["N", "Nova tarefa"],
  ["↑ ↓", "Andar entre tarefas"],
  ["Espaço", "Concluir ou reabrir"],
  ["Enter · F2", "Editar"],
  ["Tab", "Adicionar passo"],
  ["← →", "Mover passo no quadro da tarefa"],
  [PLATFORM === "macos" ? "⌫" : "Delete", "Apagar"],
  ["Esc", "Cancelar ou fechar"],
];

export function ShortcutsHelp({ onClose }: { onClose(): void }) {
  return (
    <div className="help" onClick={onClose}>
      <div className="help-card" onClick={(e) => e.stopPropagation()}>
        <h2>Atalhos</h2>
        <dl>
          {SHORTCUTS.map(([k, v]) => (
            <div key={k}>
              <dt>{v}</dt>
              <dd>
                <kbd>{k}</kbd>
              </dd>
            </div>
          ))}
        </dl>
      </div>
    </div>
  );
}
