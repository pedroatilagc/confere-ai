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
  ritualReschedule,
  ritualSendNow,
  saveConfig,
  setBotToken,
  setOpenrouterKey,
  testLlm,
  unlinkChat,
  type AgentConfig,
  type AiProvider,
  type EditableConfig,
  type ModelInfo,
  type SttProvider,
} from "../lib/config";
import { claudeCodeCommand, claudeDesktopConfig } from "../lib/mcp";

const SAVE_DELAY = 500;

export function Settings({ onClose }: { onClose(): void }) {
  const [config, setConfig] = useState<AgentConfig | null>(null);
  const [hasKey, setHasKey] = useState(false);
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

  const unlink = () => {
    unlinkChat()
      .then(() => setConfig((c) => c && { ...c, chatId: null }))
      .catch(console.error);
  };

  return (
    <div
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
        <button className="settings-close" onClick={onClose}>
          Voltar
        </button>
      </header>

      {config && (
        <>
          <section className="settings-group">
            <h2>Telegram</h2>
            <BotTokenField />
            <Field label="Chat autorizado" hint="Preenchido automaticamente quando você enviar /start ao bot.">
              <div className="secret">
                <input className="input" value={config.chatId ?? "—"} readOnly tabIndex={-1} />
                {config.chatId && (
                  <button type="button" className="secret-toggle" onClick={unlink}>
                    Desvincular
                  </button>
                )}
              </div>
            </Field>
          </section>

          <section className="settings-group">
            <div className="switch-row">
              <div>
                <h2>Agente ativo</h2>
                <p className="hint">Liga o bot do Telegram enquanto o app estiver aberto, mesmo na bandeja.</p>
              </div>
              <button
                role="switch"
                aria-checked={config.agentEnabled}
                aria-label="Agente ativo"
                className="switch"
                onClick={() => update({ agentEnabled: !config.agentEnabled })}
              >
                <span />
              </button>
            </div>
          </section>

          <section className="settings-group">
            <div className="switch-row">
              <div>
                <h2>IA</h2>
                <p className="hint">Usar IA para interpretar mensagens do Telegram. Se ela falhar, o bot usa o modo simples.</p>
              </div>
              <button
                role="switch"
                aria-checked={config.aiEnabled}
                aria-label="Usar IA para interpretar mensagens"
                className="switch"
                onClick={() => update({ aiEnabled: !config.aiEnabled })}
              >
                <span />
              </button>
            </div>
            <Field label="Provedor" hint={PROVIDER_HINT[config.aiProvider]}>
              <select
                className="input"
                value={config.aiProvider}
                onChange={(e) => update({ aiProvider: e.target.value as AiProvider, aiModel: "" })}
              >
                <option value="openrouter">OpenRouter</option>
                <option value="ollama">Ollama (local)</option>
              </select>
            </Field>
            {config.aiProvider === "openrouter" && (
              <SecretField
                label="Chave da API"
                savedHint="Guardada no Gerenciador de Credenciais do Windows."
                emptyHint="Crie uma chave em openrouter.ai/keys e cole aqui."
                placeholder="sk-or-…"
                has={hasOpenrouterKey}
                set={(key) => setOpenrouterKey(key).then(() => setHasKey(true))}
                clear={() => clearOpenrouterKey().then(() => setHasKey(false))}
              />
            )}
            <ModelField
              provider={config.aiProvider}
              value={config.aiModel}
              onChange={(aiModel) => update({ aiModel })}
            />
            <TestConnection beforeTest={flush} />
          </section>

          <section className="settings-group">
            <div className="switch-row">
              <div>
                <h2>Ritual da noite</h2>
                <p className="hint">No horário escolhido, o bot manda o balanço do dia e oferece levar as pendências para amanhã.</p>
              </div>
              <button
                role="switch"
                aria-checked={config.ritualEnabled}
                aria-label="Ritual ativo"
                className="switch"
                onClick={() => update({ ritualEnabled: !config.ritualEnabled })}
              >
                <span />
              </button>
            </div>
            <Field label="Horário">
              <input
                className="input"
                type="time"
                value={config.ritualTime}
                onChange={(e) => e.target.value && update({ ritualTime: e.target.value })}
              />
            </Field>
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
                  : "Ligue o resumo semanal e configure a IA acima para usar esta opção."
              }
              checked={config.weeklySummaryAi && config.weeklySummary && aiReady(config, hasKey)}
              disabled={!config.weeklySummary || !aiReady(config, hasKey)}
              onChange={(weeklySummaryAi) => update({ weeklySummaryAi })}
            />
            <SendRitualNow beforeSend={flush} />
            <p className="hint">O ritual só é enviado com o app aberto, mesmo minimizado ou na bandeja.</p>
          </section>

          <section className="settings-group">
            <div className="switch-row">
              <div>
                <h2>Transcrição de áudio</h2>
                <p className="hint">Entender mensagens de voz enviadas ao bot.</p>
              </div>
              <button
                role="switch"
                aria-checked={config.voiceEnabled}
                aria-label="Entender mensagens de voz"
                className="switch"
                onClick={() => update({ voiceEnabled: !config.voiceEnabled })}
              >
                <span />
              </button>
            </div>
            <Field label="Provedor" hint={STT_HINT[config.sttProvider]}>
              <select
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
            </Field>
            {config.sttProvider === "custom" && (
              <Field label="URL base" hint="Endpoint compatível com /audio/transcriptions da OpenAI.">
                <input
                  className="input"
                  value={config.sttBaseUrl}
                  onChange={(e) => update({ sttBaseUrl: e.target.value.trim() })}
                  placeholder="http://localhost:8000/v1"
                />
              </Field>
            )}
            <SecretField
              label="Chave da API"
              savedHint="Guardada no Gerenciador de Credenciais do Windows, separada da chave da IA."
              emptyHint={config.sttProvider === "custom" ? "Opcional para servidores locais." : STT_KEY_HINT[config.sttProvider]}
              placeholder="gsk_… ou sk-…"
              has={hasSttKey}
              set={setSttKey}
              clear={clearSttKey}
            />
            <Field label="Modelo">
              <input
                className="input"
                value={config.sttModel}
                onChange={(e) => update({ sttModel: e.target.value.trim() })}
                placeholder={STT_DEFAULT_MODEL[config.sttProvider] || "whisper-1"}
              />
            </Field>
            <Field label="Duração máxima">
              <select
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
            </Field>
            <p className="hint">
              Os áudios enviados ao bot vão para o provedor de transcrição escolhido. Eles não são salvos no seu
              computador.
            </p>
          </section>

          <section className="settings-group">
            <div className="switch-row">
              <div>
                <h2>Agentes de IA (MCP)</h2>
                <p className="hint">Permitir que assistentes neste computador, como o Claude, organizem suas tarefas.</p>
              </div>
              <button
                role="switch"
                aria-checked={config.mcpEnabled}
                aria-label="Permitir conexões MCP"
                className="switch"
                onClick={() => update({ mcpEnabled: !config.mcpEnabled })}
              >
                <span />
              </button>
            </div>
            <SwitchField
              label="Somente leitura"
              hint="Os assistentes veem as tarefas, mas não criam nem mudam nada."
              checked={config.mcpReadOnly}
              onChange={(mcpReadOnly) => update({ mcpReadOnly })}
            />
            <p className="hint">
              Assistentes conectados podem ler suas tarefas e passos. As notas não são compartilhadas.
            </p>
            {config.mcpEnabled && <ConnectAgents />}
          </section>

          <section className="settings-group">
            <h2>Aplicativo</h2>
            <SwitchField
              label="Ao fechar, manter na bandeja"
              hint="Fechar a janela esconde o app ao lado do relógio, e o bot e o ritual continuam funcionando. Para encerrar, clique com o botão direito no ícone e escolha Sair."
              checked={config.keepInTray}
              onChange={(keepInTray) => update({ keepInTray })}
            />
          </section>

          <p className="settings-note">
            Salvo automaticamente em <code>config.json</code>, separado das tarefas. O token do bot e as chaves da
            IA e da transcrição ficam no Gerenciador de Credenciais do Windows, nunca em arquivo.
          </p>
        </>
      )}
    </div>
  );
}

const aiReady = (c: AgentConfig, hasKey: boolean) =>
  c.aiEnabled && !!c.aiModel && (c.aiProvider === "ollama" || hasKey);

function SwitchField({
  label,
  hint,
  checked,
  disabled,
  onChange,
}: {
  label: string;
  hint: string;
  checked: boolean;
  disabled?: boolean;
  onChange(v: boolean): void;
}) {
  return (
    <div className="field switch-row">
      <div>
        <span className="field-label">{label}</span>
        <p className="hint">{hint}</p>
      </div>
      <button
        role="switch"
        aria-checked={checked}
        aria-label={label}
        className="switch"
        disabled={disabled}
        onClick={() => onChange(!checked)}
      >
        <span />
      </button>
    </div>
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
        label="Conectar o Claude Code"
        hint="Cole no terminal e abra uma sessão nova do Claude Code."
        text={claudeCodeCommand(exe)}
      />
      <CopyBlock
        label="Conectar o Claude Desktop"
        hint="Em Configurações, Desenvolvedor, clique em Editar configuração, cole no arquivo e reinicie o Claude. Se já houver outros servidores, acrescente só o confereai."
        text={claudeDesktopConfig(exe)}
      />
    </>
  );
}

function CopyBlock({ label, hint, text }: { label: string; hint: string; text: string }) {
  const [status, setStatus] = useState("Copiar");

  const copy = () => {
    navigator.clipboard
      .writeText(text)
      .then(() => setStatus("Copiado ✓"))
      .catch(() => setStatus("Falhou"))
      .finally(() => window.setTimeout(() => setStatus("Copiar"), 2000));
  };

  return (
    <div className="field">
      <span className="field-label">{label}</span>
      <div className="copy-block">
        <pre className="test-result">{text}</pre>
        <button type="button" className="secret-toggle" onClick={copy} aria-label={`${label}: copiar`}>
          {status}
        </button>
      </div>
      <p className="hint">{hint}</p>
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
    <div className="field">
      <span className="field-label">Enviar agora (teste)</span>
      <div className="secret-row">
        <span className="hint">Manda o ritual de hoje sem contar como o envio do dia.</span>
        <button type="button" className="secret-toggle" onClick={run} disabled={busy}>
          {busy ? "Enviando…" : "Enviar"}
        </button>
      </div>
      {result && <p className="hint">{result}</p>}
    </div>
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
  groq: "Crie uma chave em console.groq.com/keys e cole aqui.",
  openai: "Crie uma chave em platform.openai.com/api-keys e cole aqui.",
  custom: "",
};

const MAX_SECONDS = [30, 60, 90, 120, 180, 300];

const TEST_MESSAGE = "comprar pão e amanhã ligar pro banco";

function ModelField({ provider, value, onChange }: { provider: AiProvider; value: string; onChange(v: string): void }) {
  const [models, setModels] = useState<ModelInfo[] | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    if (provider !== "openrouter") return;
    setModels(null);
    setError("");
    listToolModels()
      .then(setModels)
      .catch((e) => setError(String(e)));
  }, [provider]);

  if (provider === "ollama") {
    return (
      <Field label="Modelo" hint="Nome do modelo baixado no Ollama, com suporte a tools.">
        <input className="input" value={value} onChange={(e) => onChange(e.target.value.trim())} placeholder="qwen3:8b" />
      </Field>
    );
  }
  return (
    <Field
      label="Modelo"
      hint={error ? `Não consegui listar os modelos: ${error}` : "Só aparecem modelos que suportam tools."}
    >
      <select className="input" value={value} onChange={(e) => onChange(e.target.value)} disabled={!models}>
        <option value="">{models ? "Escolha um modelo" : "Carregando…"}</option>
        {value && models && !models.some((m) => m.id === value) && <option value={value}>{value}</option>}
        {models?.map((m) => (
          <option key={m.id} value={m.id}>
            {m.name}
          </option>
        ))}
      </select>
    </Field>
  );
}

function TestConnection({ beforeTest }: { beforeTest(): Promise<void> }) {
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState("");

  const run = async () => {
    setBusy(true);
    setResult("");
    try {
      await beforeTest();
      const r = await testLlm(TEST_MESSAGE);
      const calls = r.toolCalls.map((c) => `${c.name} ${c.arguments}`);
      setResult(calls.length ? calls.join("\n") : `sem tools: ${r.text || "(resposta vazia)"}`);
    } catch (e) {
      setResult(`Falhou: ${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="field">
      <span className="field-label">Testar conexão</span>
      <div className="secret-row">
        <span className="hint">Envia “{TEST_MESSAGE}” e mostra o que o modelo faria, sem aplicar nada.</span>
        <button type="button" className="secret-toggle" onClick={run} disabled={busy}>
          {busy ? "Testando…" : "Testar"}
        </button>
      </div>
      {result && <pre className="test-result">{result}</pre>}
    </div>
  );
}

function BotTokenField() {
  return (
    <SecretField
      label="Token do bot"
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
  savedHint: string;
  emptyHint: string;
  placeholder: string;
  has(): Promise<boolean>;
  set(value: string): Promise<void>;
  clear(): Promise<void>;
}

function SecretField({ label, savedHint, emptyHint, placeholder, has, set, clear }: SecretFieldProps) {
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

  if (saved === null) return null;
  return (
    <Field label={label} hint={error || (saved ? savedHint : emptyHint)}>
      {saved ? (
        <div className="secret">
          <input className="input" value="Configurado ✓" readOnly tabIndex={-1} />
          <button type="button" className="secret-toggle" onClick={remove}>
            Remover
          </button>
        </div>
      ) : (
        <div className="secret-row">
          <SecretInput value={draft} onChange={setDraft} placeholder={placeholder} />
          <button type="button" className="secret-toggle" onClick={save} disabled={!draft.trim()}>
            Salvar
          </button>
        </div>
      )}
    </Field>
  );
}

function Field({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <label className="field">
      <span className="field-label">{label}</span>
      {children}
      {hint && <span className="hint">{hint}</span>}
    </label>
  );
}

function SecretInput({ value, onChange, placeholder }: { value: string; onChange(v: string): void; placeholder?: string }) {
  const [visible, setVisible] = useState(false);
  return (
    <div className="secret">
      <input
        className="input"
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
