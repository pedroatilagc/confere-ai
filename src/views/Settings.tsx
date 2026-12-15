import { useEffect, useRef, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  DEFAULT_CONFIG,
  STT_DEFAULT_MODEL,
  clearSttKey,
  hasSttKey,
  setSttKey,
  clearBotToken,
  clearOpenrouterKey,
  hasBotToken,
  hasOpenrouterKey,
  listToolModels,
  loadConfig,
  mcpExecutable,
  mcpReload,
  exportPickFolder,
  ritualReschedule,
  ritualSendNow,
  saveConfig,
  setBotToken,
  setOpenrouterKey,
  testLlm,
  unlinkChat,
  usageSummary,
  type AgentConfig,
  type AiProvider,
  type EditableConfig,
  type ModelInfo,
  type SttProvider,
  type UsagePeriod,
  type UsageSummary,
} from "../lib/config";
import { openUrl } from "@tauri-apps/plugin-opener";
import { claudeCodeCommand, claudeDesktopConfig } from "../lib/mcp";
import { exportNow, exportPending, type ExportNowResult } from "../lib/dailyExport";
import { formatCost, formatDuration, formatTokens } from "../lib/usage";
import { useTasks } from "../state/TaskContext";
import { ExternalIcon } from "../components/Icons";

const SAVE_DELAY = 500;

type SectionId = "bot" | "ai" | "voice" | "ritual" | "mcp" | "export" | "app";
type SectionSwitch = "agentEnabled" | "aiEnabled" | "voiceEnabled" | "ritualEnabled" | "mcpEnabled" | "exportEnabled";

interface Section {
  title: string;
  description: string;
  toggle?: { key: SectionSwitch; label: string };
}

const SECTIONS: Record<SectionId, Section> = {
  bot: {
    title: "Bot",
    description: "Recebe suas mensagens enquanto o app estiver aberto, mesmo na bandeja.",
    toggle: { key: "agentEnabled", label: "Ligar o bot do Telegram" },
  },
  ai: {
    title: "Inteligência",
    description: "Usa IA para entender suas mensagens. Se ela falhar, o bot usa o modo simples.",
    toggle: { key: "aiEnabled", label: "Usar IA para interpretar mensagens" },
  },
  voice: {
    title: "Voz",
    description: "Entende as mensagens de voz enviadas ao bot.",
    toggle: { key: "voiceEnabled", label: "Entender mensagens de voz" },
  },
  ritual: {
    title: "Ritual da noite",
    description: "O bot manda o balanço do dia e oferece levar as pendências para amanhã.",
    toggle: { key: "ritualEnabled", label: "Ritual ativo" },
  },
  mcp: {
    title: "Assistentes",
    description: "Permite que o Claude e outros assistentes deste computador organizem suas tarefas (MCP).",
    toggle: { key: "mcpEnabled", label: "Permitir conexões MCP" },
  },
  export: {
    title: "Exportação",
    description: "Guarda um arquivo Markdown por dia numa pasta sua, além dos 7 dias do app. Nada sai do computador.",
    toggle: { key: "exportEnabled", label: "Exportar meus dias em Markdown" },
  },
  app: { title: "Aplicativo", description: "Como o ConfereAí se comporta no Windows." },
};

const GROUPS: { title: string; sections: SectionId[] }[] = [
  { title: "Telegram", sections: ["bot", "ai", "voice", "ritual"] },
  { title: "Computador", sections: ["mcp", "export", "app"] },
];

export function Settings({ onClose }: { onClose(): void }) {
  const [config, setConfig] = useState<AgentConfig | null>(null);
  const [hasKey, setHasKey] = useState(false);
  const [models, setModels] = useState<ModelInfo[] | null>(null);
  const [usageVersion, setUsageVersion] = useState(0);
  const [section, setSection] = useState<SectionId>("bot");
  const { tasks, today } = useTasks();
  const root = useRef<HTMLDivElement>(null);
  const timer = useRef<number | undefined>(undefined);
  const pending = useRef<Partial<EditableConfig> | null>(null);

  useEffect(() => {
    const refreshChat = () => loadConfig().then((c) => setConfig((prev) => prev && { ...prev, chatId: c.chatId }));
    const off = listen("agent://config", refreshChat);
    return () => {
      off.then((fn) => fn());
    };
  }, []);

  useEffect(() => {
    hasOpenrouterKey().then(setHasKey).catch(console.error);
  }, []);

  useEffect(() => {
    loadConfig()
      .then(setConfig)
      .catch((e) => {
        console.error(e);
        setConfig(DEFAULT_CONFIG);
      });
    return () => {
      window.clearTimeout(timer.current);
      if (pending.current) persist(pending.current);
    };
  }, []);

  const update = (patch: Partial<EditableConfig>) => {
    setConfig((c) => ({ ...(c ?? DEFAULT_CONFIG), ...patch }));
    const toSave = { ...pending.current, ...patch };
    pending.current = toSave;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      pending.current = null;
      persist(toSave);
    }, SAVE_DELAY);
  };

  const flush = async () => {
    window.clearTimeout(timer.current);
    const toSave = pending.current;
    pending.current = null;
    if (toSave) await saveConfig(toSave).then(applyConfig);
  };

  const openSection = (id: SectionId) => {
    setSection(id);
    root.current?.closest(".page")?.scrollTo(0, 0);
  };

  const { title, description, toggle } = SECTIONS[section];

  const refreshExport = () =>
    loadConfig()
      .then((c) => setConfig((prev) => prev && { ...prev, exportError: c.exportError, exportLastDate: c.exportLastDate }))
      .catch(console.error);

  const catchUp = async () => {
    await flush();
    await exportPending(tasks, today).catch(() => undefined);
    await refreshExport();
  };

  const pickFolder = async () => {
    const dir = await exportPickFolder().catch(() => null);
    if (!dir) return;
    update({ exportDir: dir, exportError: null });
    await catchUp();
  };

  const runExportNow = async () => {
    await flush();
    const result = await exportNow(tasks, today);
    await refreshExport();
    return result;
  };

  const unlink = () => {
    unlinkChat()
      .then(() => setConfig((c) => c && { ...c, chatId: null }))
      .catch(console.error);
  };

  return (
    <div
      ref={root}
      className="settings"
      onKeyDown={(e) => {
        if (e.key === "Escape") onClose();
      }}
    >
      <header className="header">
        <div>
          <p className="eyebrow">Ctrl + ,</p>
          <h1 className="title">Configurações</h1>
        </div>
        <div className="settings-actions">
          <span className="settings-saved">Salvo automaticamente</span>
          <button className="settings-close" onClick={onClose}>
            Voltar
          </button>
        </div>
      </header>

      {config && (
        <div className="settings-layout">
          <nav className="settings-nav" aria-label="Seções das configurações">
            {GROUPS.map((group) => (
              <div key={group.title} role="group" aria-label={group.title}>
                <p className="settings-nav-title">{group.title}</p>
                <div className="settings-nav-items">
                  {group.sections.map((id) => {
                    const item = SECTIONS[id];
                    const on = item.toggle && config[item.toggle.key];
                    return (
                      <button key={id} type="button" aria-current={id === section} onClick={() => openSection(id)}>
                        {item.title}
                        {item.toggle && (
                          <span className={`state-dot${on ? " on" : ""}`} role="img" aria-label={on ? "ligado" : "desligado"} />
                        )}
                      </button>
                    );
                  })}
                </div>
              </div>
            ))}
          </nav>

          <section key={section} aria-labelledby="settings-section">
            <div className="settings-head">
              <div>
                <h2 id="settings-section">{title}</h2>
                <p>{description}</p>
              </div>
              {toggle && (
                <Switch
                  label={toggle.label}
                  checked={config[toggle.key]}
                  onChange={(v) => {
                    update({ [toggle.key]: v });
                    if (toggle.key === "exportEnabled" && v) catchUp();
                  }}
                />
              )}
            </div>

            {section === "bot" && (
              <>
                <BotTokenField />
                <Row label="Chat autorizado" hint="Preenchido automaticamente quando você enviar /start ao bot.">
                  <span className="row-value">{config.chatId ?? "—"}</span>
                  {config.chatId && (
                    <button type="button" className="row-btn" onClick={unlink}>
                      Desvincular
                    </button>
                  )}
                </Row>
              </>
            )}

            {section === "ai" && (
              <>
                <Row label="Provedor" htmlFor="ai-provider" hint={PROVIDER_HINT[config.aiProvider]}>
                  <select
                    id="ai-provider"
                    className="input"
                    value={config.aiProvider}
                    onChange={(e) => update({ aiProvider: e.target.value as AiProvider, aiModel: "" })}
                  >
                    <option value="openrouter">OpenRouter</option>
                    <option value="ollama">Ollama (local)</option>
                  </select>
                </Row>
                {config.aiProvider === "openrouter" && (
                  <SecretField
                    label="Chave da API"
                    savedLabel="Configurada ✓"
                    savedHint="Guardada no Gerenciador de Credenciais do Windows."
                    emptyHint="Crie uma chave na OpenRouter (ícone ao lado do nome) e cole aqui."
                    placeholder="sk-or-…"
                    link={{ url: OPENROUTER_KEYS_URL, label: "Abrir as chaves da API da OpenRouter no navegador" }}
                    has={hasOpenrouterKey}
                    set={(key) => setOpenrouterKey(key).then(() => setHasKey(true))}
                    clear={() => clearOpenrouterKey().then(() => setHasKey(false))}
                  />
                )}
                <ModelField
                  provider={config.aiProvider}
                  value={config.aiModel}
                  models={models}
                  onModels={setModels}
                  onChange={(aiModel) => update({ aiModel })}
                />
                <TestConnection beforeTest={flush} onDone={() => setUsageVersion((v) => v + 1)} />
                <UsagePanel version={usageVersion} />
              </>
            )}

            {section === "voice" && (
              <>
                <Row label="Provedor" htmlFor="stt-provider" hint={STT_HINT[config.sttProvider]}>
                  <select
                    id="stt-provider"
                    className="input"
                    value={config.sttProvider}
                    onChange={(e) => {
                      const sttProvider = e.target.value as SttProvider;
                      update({ sttProvider, sttModel: STT_DEFAULT_MODEL[sttProvider] });
                    }}
                  >
                    <option value="groq">Groq</option>
                    <option value="openai">OpenAI</option>
                    <option value="custom">Personalizado</option>
                  </select>
                </Row>
                {config.sttProvider === "custom" && (
                  <Row label="URL base" htmlFor="stt-url" hint="Endpoint compatível com /audio/transcriptions da OpenAI.">
                    <input
                      id="stt-url"
                      className="input"
                      value={config.sttBaseUrl}
                      onChange={(e) => update({ sttBaseUrl: e.target.value.trim() })}
                      placeholder="http://localhost:8000/v1"
                    />
                  </Row>
                )}
                <SecretField
                  label="Chave da API"
                  savedLabel="Configurada ✓"
                  savedHint="Guardada no Gerenciador de Credenciais do Windows, separada da chave da IA."
                  emptyHint={config.sttProvider === "custom" ? "Opcional para servidores locais." : STT_KEY_HINT[config.sttProvider]}
                  placeholder="gsk_… ou sk-…"
                  link={STT_KEYS_LINK[config.sttProvider]}
                  has={hasSttKey}
                  set={setSttKey}
                  clear={clearSttKey}
                />
                <Row label="Modelo" htmlFor="stt-model">
                  <input
                    id="stt-model"
                    className="input"
                    value={config.sttModel}
                    onChange={(e) => update({ sttModel: e.target.value.trim() })}
                    placeholder={STT_DEFAULT_MODEL[config.sttProvider] || "whisper-1"}
                  />
                </Row>
                <Row label="Duração máxima" htmlFor="stt-seconds">
                  <select
                    id="stt-seconds"
                    className="input"
                    value={config.voiceMaxSeconds}
                    onChange={(e) => update({ voiceMaxSeconds: Number(e.target.value) })}
                  >
                    {MAX_SECONDS.map((s) => (
                      <option key={s} value={s}>
                        {s} s
                      </option>
                    ))}
                  </select>
                </Row>
                <p className="settings-note">
                  Os áudios enviados ao bot vão para o provedor de transcrição escolhido. Eles não são salvos no seu
                  computador.
                </p>
              </>
            )}

            {section === "ritual" && (
              <>
                <Row label="Horário" htmlFor="ritual-time" hint="Só é enviado com o app aberto ou na bandeja.">
                  <input
                    id="ritual-time"
                    className="input"
                    type="time"
                    value={config.ritualTime}
                    onChange={(e) => e.target.value && update({ ritualTime: e.target.value })}
                  />
                </Row>
                <SwitchField
                  label="Resumo semanal"
                  hint="Aos domingos, junto do ritual, um balanço dos últimos 7 dias. Feito no próprio app, sem enviar nada para fora."
                  checked={config.weeklySummary}
                  onChange={(weeklySummary) => update({ weeklySummary })}
                />
                <SwitchField
                  label="Resumo semanal com IA"
                  hint={
                    aiReady(config, hasKey)
                      ? "O texto das suas tarefas e notas da semana será enviado ao provedor de IA configurado. Com Ollama, nada sai do computador."
                      : "Ligue o resumo semanal e configure a IA em Inteligência para usar esta opção."
                  }
                  checked={config.weeklySummaryAi && config.weeklySummary && aiReady(config, hasKey)}
                  disabled={!config.weeklySummary || !aiReady(config, hasKey)}
                  onChange={(weeklySummaryAi) => update({ weeklySummaryAi })}
                />
                <SendRitualNow beforeSend={flush} />
              </>
            )}

            {section === "mcp" && (
              <>
                <SwitchField
                  label="Somente leitura"
                  hint="Os assistentes veem as tarefas, mas não criam nem mudam nada."
                  checked={config.mcpReadOnly}
                  onChange={(mcpReadOnly) => update({ mcpReadOnly })}
                />
                {config.mcpEnabled && <ConnectAgents />}
                <p className="settings-note">
                  Assistentes conectados podem ler suas tarefas e passos. As notas não são compartilhadas.
                </p>
              </>
            )}

            {section === "export" && (
              <>
                {config.exportError && (
                  <p className="settings-alert" role="alert">
                    Exportação pausada. {config.exportError}
                  </p>
                )}
                <Row label="Pasta de destino" hint={config.exportDir ?? "Nenhuma pasta escolhida."}>
                  <button type="button" className="row-btn" onClick={pickFolder}>
                    {config.exportDir ? "Trocar" : "Escolher"}
                  </button>
                </Row>
                <ExportNow disabled={!config.exportDir} run={runExportNow} />
                <p className="settings-note">
                  Na virada do dia, o app exporta o dia que terminou. Ao abrir, exporta os dias da última semana que
                  ficaram faltando. Exportar de novo substitui o arquivo do dia. O app só pode gravar nessa pasta.
                </p>
              </>
            )}

            {section === "app" && (
              <>
                <SwitchField
                  label="Ao fechar, manter na bandeja"
                  hint="Fechar a janela esconde o app ao lado do relógio, e o bot e o ritual continuam funcionando. Para encerrar, clique com o botão direito no ícone e escolha Sair."
                  checked={config.keepInTray}
                  onChange={(keepInTray) => update({ keepInTray })}
                />
                <p className="settings-note">
                  As configurações ficam em <code>config.json</code>, separado das tarefas. O token do bot e as chaves
                  da IA e da transcrição ficam no Gerenciador de Credenciais do Windows, nunca em arquivo.
                </p>
              </>
            )}
          </section>
        </div>
      )}
    </div>
  );
}

const aiReady = (c: AgentConfig, hasKey: boolean) =>
  c.aiEnabled && !!c.aiModel && (c.aiProvider === "ollama" || hasKey);

function Switch({
  label,
  checked,
  disabled,
  onChange,
}: {
  label: string;
  checked: boolean;
  disabled?: boolean;
  onChange(v: boolean): void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      className="switch"
      disabled={disabled}
      onClick={() => onChange(!checked)}
    >
      <span />
    </button>
  );
}

function SwitchField({
  label,
  hint,
  ...control
}: {
  label: string;
  hint: string;
  checked: boolean;
  disabled?: boolean;
  onChange(v: boolean): void;
}) {
  return (
    <Row label={label} hint={hint} layout="compact">
      <Switch label={label} {...control} />
    </Row>
  );
}

const persist = (patch: Partial<EditableConfig>) => {
  saveConfig(patch).then(applyConfig).catch(console.error);
};

const applyConfig = async () => {
  await ritualReschedule();
  await mcpReload();
};

function ConnectAgents() {
  const [exe, setExe] = useState("");

  useEffect(() => {
    mcpExecutable().then(setExe).catch(console.error);
  }, []);

  if (!exe) return null;
  return (
    <>
      <CopyBlock
        label="Claude Code"
        hint="Cole no terminal e abra uma sessão nova do Claude Code."
        text={claudeCodeCommand(exe)}
      />
      <CopyBlock
        label="Claude Desktop"
        hint="Em Configurações, Desenvolvedor, clique em Editar configuração, cole no arquivo e reinicie o Claude. Se já houver outros servidores, acrescente só o confereai."
        text={claudeDesktopConfig(exe)}
      />
    </>
  );
}

function CopyBlock({ label, hint, text }: { label: string; hint: string; text: string }) {
  const [status, setStatus] = useState("Copiar");
  const [visible, setVisible] = useState(false);

  const copy = () => {
    navigator.clipboard
      .writeText(text)
      .then(() => setStatus("Copiado ✓"))
      .catch(() => setStatus("Falhou"))
      .finally(() => window.setTimeout(() => setStatus("Copiar"), 2000));
  };

  return (
    <Row
      label={label}
      hint={hint}
      layout="compact"
      below={visible && <pre className="test-result">{text}</pre>}
    >
      <button
        type="button"
        className="row-btn"
        onClick={() => setVisible((v) => !v)}
        aria-expanded={visible}
        aria-label={`${label}: ${visible ? "ocultar" : "ver"} configuração`}
      >
        {visible ? "Ocultar" : "Ver"}
      </button>
      <button type="button" className="row-btn" onClick={copy} aria-label={`${label}: copiar`}>
        {status}
      </button>
    </Row>
  );
}

const EXPORT_MESSAGES: Record<ExportNowResult, string> = {
  exported: "Pronto. O arquivo de hoje está na pasta.",
  empty: "Hoje ainda não tem tarefas, então não há o que exportar.",
  "no-folder": "Escolha uma pasta primeiro.",
  failed: "Não deu certo. Veja o aviso acima.",
};

function ExportNow({ disabled, run }: { disabled: boolean; run(): Promise<ExportNowResult> }) {
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState("");

  const click = async () => {
    setBusy(true);
    setResult("");
    setResult(EXPORT_MESSAGES[await run().catch((): ExportNowResult => "failed")]);
    setBusy(false);
  };

  return (
    <Row
      label="Exportar agora"
      hint="Grava o arquivo de hoje e retoma a exportação se ela estiver pausada."
      layout="compact"
      below={result && <p role="status">{result}</p>}
    >
      <button type="button" className="row-btn" onClick={click} disabled={busy || disabled}>
        {busy ? "Exportando…" : "Exportar"}
      </button>
    </Row>
  );
}

function UsagePanel({ version }: { version: number }) {
  const [usage, setUsage] = useState<UsageSummary | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    usageSummary()
      .then(setUsage)
      .catch(() => setFailed(true));
  }, [version]);

  if (failed) return <p className="settings-alert" role="alert">Não consegui ler o registro de consumo.</p>;
  if (!usage) return null;
  return (
    <section className="usage-panel" aria-labelledby="usage-title">
      <h3 id="usage-title">Consumo</h3>
      <p>Quanto o bot consumiu dos modelos. Os números ficam só neste computador.</p>
      <UsageTable title="Hoje" period={usage.today} />
      <UsageTable title="Últimos 7 dias" period={usage.week} />
      <p className="settings-note">
        Conta mensagens ao bot, resumo semanal com IA e testes de conexão. O custo é o informado pelo provedor, em
        dólares; “—” quer dizer que ele não foi informado. Com Ollama, o custo é zero.
      </p>
    </section>
  );
}

function UsageTable({ title, period }: { title: string; period: UsagePeriod }) {
  return (
    <div className="usage">
      <h4>{title}</h4>
      {period.models.length > 0 ? (
        <table>
          <thead>
            <tr>
              <th scope="col">Modelo</th>
              <th scope="col">Entrada</th>
              <th scope="col">Saída</th>
              <th scope="col">Custo</th>
            </tr>
          </thead>
          <tbody>
            {period.models.map((m) => (
              <tr key={`${m.provider} ${m.model}`}>
                <th scope="row">{m.model}</th>
                <td>{formatTokens(m.tokensIn)}</td>
                <td>{formatTokens(m.tokensOut)}</td>
                <td>{formatCost(m.cost)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : (
        <p>Nenhum consumo de IA.</p>
      )}
      <p>Áudio transcrito: {formatDuration(period.audioSeconds)}</p>
    </div>
  );
}

function SendRitualNow({ beforeSend }: { beforeSend(): Promise<void> }) {
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState("");

  const run = async () => {
    setBusy(true);
    setResult("");
    try {
      await beforeSend();
      await ritualSendNow();
      setResult("Enviado. Confira o Telegram.");
    } catch (e) {
      setResult(`Falhou: ${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Row
      label="Enviar agora (teste)"
      hint="Manda o ritual de hoje sem contar como o envio do dia."
      layout="compact"
      below={result && <p role="status">{result}</p>}
    >
      <button type="button" className="row-btn" onClick={run} disabled={busy}>
        {busy ? "Enviando…" : "Enviar"}
      </button>
    </Row>
  );
}

const PROVIDER_HINT: Record<AiProvider, string> = {
  openrouter: "Acesso a vários modelos com uma chave. O texto das mensagens vai para o provedor.",
  ollama: "Roda no seu computador. Nada sai da máquina; o Ollama precisa estar aberto.",
};

const STT_HINT: Record<SttProvider, string> = {
  groq: "Whisper rápido e com plano gratuito.",
  openai: "Modelos de transcrição da OpenAI, cobrados por minuto.",
  custom: "Qualquer servidor compatível com a API de transcrição da OpenAI.",
};

const STT_KEY_HINT: Record<SttProvider, string> = {
  groq: "Crie uma chave na Groq (ícone ao lado do nome) e cole aqui.",
  openai: "Crie uma chave na OpenAI (ícone ao lado do nome) e cole aqui.",
  custom: "",
};

const STT_KEYS_LINK: Record<SttProvider, { url: string; label: string } | undefined> = {
  groq: { url: "https://console.groq.com/keys", label: "Abrir as chaves da API da Groq no navegador" },
  openai: { url: "https://platform.openai.com/api-keys", label: "Abrir as chaves da API da OpenAI no navegador" },
  custom: undefined,
};

const OPENROUTER_KEYS_URL = "https://openrouter.ai/settings/keys";

const MAX_SECONDS = [30, 60, 90, 120, 180, 300];

const TEST_MESSAGE = "comprar pão e amanhã ligar pro banco";

interface ModelFieldProps {
  provider: AiProvider;
  value: string;
  models: ModelInfo[] | null;
  onModels(models: ModelInfo[]): void;
  onChange(v: string): void;
}

function ModelField({ provider, value, models, onModels, onChange }: ModelFieldProps) {
  const [error, setError] = useState("");

  useEffect(() => {
    if (provider !== "openrouter" || models) return;
    setError("");
    listToolModels()
      .then(onModels)
      .catch((e) => setError(String(e)));
  }, [provider, models, onModels]);

  if (provider === "ollama") {
    return (
      <Row label="Modelo" htmlFor="ai-model" hint="Nome do modelo baixado no Ollama, com suporte a tools.">
        <input
          id="ai-model"
          className="input"
          value={value}
          onChange={(e) => onChange(e.target.value.trim())}
          placeholder="qwen3:8b"
        />
      </Row>
    );
  }
  return (
    <Row
      label="Modelo"
      htmlFor="ai-model"
      hint={error ? `Não consegui listar os modelos: ${error}` : "Só aparecem modelos que suportam tools."}
    >
      <select id="ai-model" className="input" value={value} onChange={(e) => onChange(e.target.value)} disabled={!models}>
        <option value="">{models ? "Escolha um modelo" : "Carregando…"}</option>
        {value && !models?.some((m) => m.id === value) && <option value={value}>{value}</option>}
        {models?.map((m) => (
          <option key={m.id} value={m.id}>
            {m.name}
          </option>
        ))}
      </select>
    </Row>
  );
}

function TestConnection({ beforeTest, onDone }: { beforeTest(): Promise<void>; onDone(): void }) {
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState("");

  const run = async () => {
    setBusy(true);
    setResult("");
    try {
      await beforeTest();
      const r = await testLlm(TEST_MESSAGE);
      onDone();
      const calls = r.toolCalls.map((c) => `${c.name} ${c.arguments}`);
      setResult(calls.length ? calls.join("\n") : `sem tools: ${r.text || "(resposta vazia)"}`);
    } catch (e) {
      setResult(`Falhou: ${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Row
      label="Testar conexão"
      hint={`Envia “${TEST_MESSAGE}” e mostra o que o modelo faria, sem aplicar nada.`}
      layout="compact"
      below={result && <pre className="test-result" role="status">{result}</pre>}
    >
      <button type="button" className="row-btn" onClick={run} disabled={busy}>
        {busy ? "Testando…" : "Testar"}
      </button>
    </Row>
  );
}

function BotTokenField() {
  return (
    <SecretField
      label="Token do bot"
      savedLabel="Configurado ✓"
      savedHint="Guardado no Gerenciador de Credenciais do Windows."
      emptyHint="Crie o seu bot no @BotFather e cole o token aqui."
      placeholder="123456:ABC…"
      has={hasBotToken}
      set={setBotToken}
      clear={clearBotToken}
    />
  );
}

interface SecretFieldProps {
  label: string;
  savedLabel: string;
  savedHint: string;
  emptyHint: string;
  placeholder: string;
  link?: { url: string; label: string };
  has(): Promise<boolean>;
  set(value: string): Promise<void>;
  clear(): Promise<void>;
}

function SecretField({ label, savedLabel, savedHint, emptyHint, placeholder, link, has, set, clear }: SecretFieldProps) {
  const [saved, setSaved] = useState<boolean | null>(null);
  const [draft, setDraft] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    has().then(setSaved).catch(() => setSaved(false));
  }, [has]);

  const save = () => {
    set(draft)
      .then(() => {
        setDraft("");
        setError("");
        setSaved(true);
      })
      .catch((e) => setError(String(e)));
  };
  const remove = () => {
    clear().then(() => setSaved(false)).catch((e) => setError(String(e)));
  };
  const action = link && (
    <button
      type="button"
      className="row-link"
      onClick={() => openUrl(link.url).catch((e) => setError(String(e)))}
      aria-label={link.label}
      title={link.label}
    >
      <ExternalIcon />
    </button>
  );

  if (saved !== false) {
    return (
      <Row label={label} action={action} hint={error || savedHint}>
        {saved && (
          <>
            <span className="row-value">{savedLabel}</span>
            <button type="button" className="row-btn" onClick={remove}>
              Remover
            </button>
          </>
        )}
      </Row>
    );
  }
  return (
    <Row label={label} action={action} hint={error || emptyHint} layout="stacked">
      <SecretInput label={label} value={draft} onChange={setDraft} placeholder={placeholder} />
      <button type="button" className="row-btn" onClick={save} disabled={!draft.trim()}>
        Salvar
      </button>
    </Row>
  );
}

interface RowProps {
  label: string;
  action?: ReactNode;
  hint?: string;
  htmlFor?: string;
  layout?: "compact" | "stacked";
  below?: ReactNode;
  children: ReactNode;
}

function Row({ label, action, hint, htmlFor, layout, below, children }: RowProps) {
  return (
    <div className={`row${layout ? ` ${layout}` : ""}`}>
      <div>
        {htmlFor ? (
          <label className="row-label" htmlFor={htmlFor}>
            {label}
          </label>
        ) : (
          <span className="row-label">{label}</span>
        )}
        {action}
        {hint && <p>{hint}</p>}
      </div>
      <div className="row-control">{children}</div>
      {below && <div className="row-below">{below}</div>}
    </div>
  );
}

interface SecretInputProps {
  label: string;
  value: string;
  onChange(v: string): void;
  placeholder?: string;
}

function SecretInput({ label, value, onChange, placeholder }: SecretInputProps) {
  const [visible, setVisible] = useState(false);
  return (
    <div className="secret">
      <input
        className="input"
        aria-label={label}
        type={visible ? "text" : "password"}
        value={value}
        onChange={(e) => onChange(e.target.value.trim())}
        placeholder={placeholder}
        autoComplete="off"
        spellCheck={false}
      />
      <button type="button" className="secret-toggle" onClick={() => setVisible((v) => !v)}>
        {visible ? "Ocultar" : "Mostrar"}
      </button>
    </div>
  );
}
