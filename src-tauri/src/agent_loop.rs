use std::fs;
use std::future::Future;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

use chrono::NaiveDate;
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, Runtime};

use crate::conversation::Conversations;
use crate::llm::{ChatMessage, ChatModel, HttpModel, LlmError, ToolCall};
use crate::{agent, commands, llm, telegram};

pub const MAX_ROUNDS: u32 = 5;
const LOG_FILE: &str = "agent-log.jsonl";
static LOG_LOCK: Mutex<()> = Mutex::new(());
const LOG_RETENTION_MS: i64 = 7 * 24 * 60 * 60 * 1000;
const MAX_REPLY_CHARS: usize = 1000;
const FALLBACK_NOTICE: &str = "IA indisponível, usei o modo simples.";

pub trait ToolExecutor {
    fn list(&self, date: &str) -> Value;
    fn apply(&self, cmd: Value) -> impl Future<Output = Option<Value>> + Send;
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub text: String,
    pub rounds: u32,
    pub tools: Vec<String>,
    pub applied: Vec<Value>,
    pub rejected: Vec<Value>,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub cost: Option<f64>,
    pub exhausted: bool,
    pub error: Option<LlmError>,
}

impl Outcome {
    pub fn needs_fallback(&self) -> bool {
        self.applied.is_empty() && (self.error.is_some() || self.exhausted)
    }

    pub fn reply(&self) -> String {
        let text = self.text.trim();
        if self.error.is_some() || self.exhausted || text.is_empty() {
            return telegram::format_reply(&self.result());
        }
        text.chars().take(MAX_REPLY_CHARS).collect()
    }

    fn result(&self) -> Value {
        json!({ "applied": self.applied, "rejected": self.rejected })
    }
}

pub async fn run(
    model: &impl ChatModel,
    exec: &impl ToolExecutor,
    history: &[ChatMessage],
    message: &str,
    today: NaiveDate,
) -> Outcome {
    let tools = llm::tools();
    let mut messages = vec![ChatMessage::system(agent::system_prompt(today))];
    messages.extend(history.iter().cloned());
    messages.push(ChatMessage::user(message));
    let mut out = Outcome::default();
    let mut replies = 0;

    while out.rounds < MAX_ROUNDS {
        out.rounds += 1;
        let resp = match model.chat(&messages, &tools).await {
            Ok(r) => r,
            Err(e) => {
                out.error = Some(e);
                return out;
            }
        };
        let usage = resp.usage.unwrap_or_default();
        out.tokens_in += usage.prompt_tokens;
        out.tokens_out += usage.completion_tokens;
        out.cost = match replies {
            0 => usage.cost,
            _ => out.cost.zip(usage.cost).map(|(a, b)| a + b),
        };
        replies += 1;
        let calls = resp.message.tool_calls.clone().unwrap_or_default();
        if calls.is_empty() {
            out.text = resp.message.content.unwrap_or_default();
            return out;
        }
        messages.push(resp.message);
        for call in calls {
            out.tools.push(call.function.name.clone());
            let reply = execute(exec, &call, today, &mut out).await;
            messages.push(ChatMessage::tool(call.id, reply));
        }
    }
    out.exhausted = true;
    out
}

async fn execute(
    exec: &impl ToolExecutor,
    call: &ToolCall,
    today: NaiveDate,
    out: &mut Outcome,
) -> String {
    let args: Value = match serde_json::from_str(&call.function.arguments) {
        Ok(v @ Value::Object(_)) => v,
        _ => return "✗ argumentos inválidos: esperava um objeto JSON".into(),
    };
    if call.function.name == "list_tasks" {
        return match day_to_date(&args, today) {
            Ok(date) => exec.list(&date).to_string(),
            Err(e) => format!("✗ {e}"),
        };
    }
    let cmd = match to_command(&call.function.name, &args, today) {
        Ok(c) => c,
        Err(e) => return format!("✗ {e}"),
    };
    let Some(result) = exec.apply(cmd).await else {
        return "✗ o app não respondeu".into();
    };
    let applied = result["applied"].as_array().cloned().unwrap_or_default();
    let rejected = result["rejected"].as_array().cloned().unwrap_or_default();
    let reply = match rejected.first() {
        Some(r) => format!(
            "✗ recusada: {}",
            r["reason"].as_str().unwrap_or("motivo desconhecido")
        ),
        None if !applied.is_empty() => "✓ aplicada".into(),
        None => "✗ nada foi aplicado".into(),
    };
    out.applied.extend(applied);
    out.rejected.extend(rejected);
    reply
}

fn to_command(name: &str, args: &Value, today: NaiveDate) -> Result<Value, String> {
    let s = |key: &str| {
        args[key]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| format!("argumento \"{key}\" ausente ou inválido"))
    };
    Ok(match name {
        "add_task" => {
            json!({ "type": "add_task", "text": s("text")?, "date": day_to_date(args, today)? })
        }
        "add_subtask" => {
            json!({ "type": "add_subtask", "taskId": s("task_id")?, "text": s("text")? })
        }
        "complete_task" => json!({ "type": "complete_task", "taskId": s("task_id")? }),
        "complete_subtask" => {
            json!({ "type": "complete_subtask", "taskId": s("task_id")?, "subtaskId": s("subtask_id")? })
        }
        "move_task" => {
            json!({ "type": "move_task", "taskId": s("task_id")?, "date": day_to_date(args, today)? })
        }
        other => return Err(format!("ferramenta desconhecida: {other}")),
    })
}

fn day_to_date(args: &Value, today: NaiveDate) -> Result<String, String> {
    let date = match args["day"].as_str() {
        Some("today") => today,
        Some("tomorrow") => today.succ_opt().unwrap_or(today),
        _ => return Err("\"day\" precisa ser \"today\" ou \"tomorrow\"".into()),
    };
    Ok(date.format("%Y-%m-%d").to_string())
}

pub(crate) fn step_status(step: &Value) -> &'static str {
    if step["done"] == true {
        "done"
    } else if step["doing"] == true {
        "doing"
    } else {
        "todo"
    }
}

pub fn tasks_on(all: &[Value], date: &str) -> Value {
    let mut tasks: Vec<&Value> = all.iter().filter(|t| t["date"] == date).collect();
    tasks.sort_by(|a, b| {
        a["order"]
            .as_f64()
            .unwrap_or(0.0)
            .total_cmp(&b["order"].as_f64().unwrap_or(0.0))
    });
    tasks
        .into_iter()
        .map(|t| {
            let subtasks: Vec<Value> = t["subtasks"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|s| json!({ "id": s["id"], "text": s["text"], "done": s["done"], "status": step_status(s) }))
                .collect();
            json!({ "id": t["id"], "text": t["text"], "status": t["status"], "has_note": t["note"].is_object(), "subtasks": subtasks })
        })
        .collect()
}

struct AppExecutor<'a, R: Runtime> {
    app: &'a AppHandle<R>,
}

impl<R: Runtime> ToolExecutor for AppExecutor<'_, R> {
    fn list(&self, date: &str) -> Value {
        tasks_on(&commands::all_tasks(self.app), date)
    }

    fn apply(&self, cmd: Value) -> impl Future<Output = Option<Value>> + Send {
        commands::dispatch(self.app, vec![cmd], commands::Origin::Telegram)
    }
}

#[derive(Debug, Default, Serialize)]
pub struct LogEntry {
    pub ts: i64,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub latency_ms: u64,
    pub rounds: u32,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub cost: Option<f64>,
    pub tools: Vec<String>,
    pub applied: usize,
    pub rejected: usize,
    pub fallback: bool,
    pub error_kind: Option<String>,
}

impl LogEntry {
    fn from_outcome(out: &Outcome, ts: i64, latency_ms: u64) -> Self {
        Self {
            ts,
            latency_ms,
            rounds: out.rounds,
            tokens_in: out.tokens_in,
            tokens_out: out.tokens_out,
            cost: out.cost,
            tools: out.tools.clone(),
            applied: out.applied.len(),
            rejected: out.rejected.len(),
            fallback: out.needs_fallback(),
            error_kind: out
                .error
                .as_ref()
                .map(|e| e.kind().to_string())
                .or_else(|| out.exhausted.then(|| "max_rounds".to_string())),
            ..Self::default()
        }
    }
}

pub fn append_log<T: Serialize>(path: &Path, ts: i64, entry: &T) -> std::io::Result<()> {
    let cutoff = ts - LOG_RETENTION_MS;
    let existing = fs::read_to_string(path).unwrap_or_default();
    let mut lines: Vec<String> = existing
        .lines()
        .filter(|l| {
            serde_json::from_str::<Value>(l)
                .ok()
                .and_then(|v| v["ts"].as_i64())
                .is_some_and(|ts| ts >= cutoff)
        })
        .map(str::to_string)
        .collect();
    lines.push(serde_json::to_string(entry).map_err(std::io::Error::other)?);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, lines.join("\n") + "\n")
}

pub fn log_event<R: Runtime, T: Serialize>(app: &AppHandle<R>, ts: i64, entry: &T) {
    let _writing = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(dir) = app.path().app_data_dir()
        && let Err(e) = append_log(&dir.join(LOG_FILE), ts, entry)
    {
        eprintln!("[agent] log: {}", e.kind());
    }
}

pub fn read_log<R: Runtime>(app: &AppHandle<R>) -> String {
    let _reading = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    app.path()
        .app_data_dir()
        .ok()
        .and_then(|dir| fs::read_to_string(dir.join(LOG_FILE)).ok())
        .unwrap_or_default()
}

pub async fn reply<R: Runtime>(app: &AppHandle<R>, chat: &str, text: &str) -> String {
    let conversations = app.state::<Conversations>();
    let history = conversations.history(chat, Instant::now());
    let answer = answer(app, &history, text).await;
    conversations.push(
        chat,
        [
            ChatMessage::user(text),
            ChatMessage::assistant(answer.clone()),
        ],
        Instant::now(),
    );
    answer
}

async fn answer<R: Runtime>(app: &AppHandle<R>, history: &[ChatMessage], text: &str) -> String {
    let today = chrono::Local::now().date_naive();
    let started = Instant::now();
    let (outcome, provider, model) = match llm::model_config(app) {
        Ok(config) => {
            let model = HttpModel::new(config);
            let out = run(&model, &AppExecutor { app }, history, text, today).await;
            let c = model.config();
            (
                out,
                Some(c.provider.name().to_string()),
                Some(c.model.clone()),
            )
        }
        Err(e) => (
            Outcome {
                error: Some(e),
                ..Outcome::default()
            },
            None,
            None,
        ),
    };

    let mut entry = LogEntry::from_outcome(
        &outcome,
        chrono::Utc::now().timestamp_millis(),
        started.elapsed().as_millis() as u64,
    );
    entry.provider = provider;
    entry.model = model;
    log_event(app, entry.ts, &entry);

    if !outcome.needs_fallback() {
        return outcome.reply();
    }
    match commands::dispatch(app, telegram::to_commands(text), commands::Origin::Telegram).await {
        Some(result) => format!("{FALLBACK_NOTICE}\n{}", telegram::format_reply(&result)),
        None => "Não consegui falar com o app. A janela está aberta?".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::{ChatResponse, FunctionCall, Usage};

    struct MockModel {
        replies: Mutex<Vec<Result<ChatResponse, LlmError>>>,
        seen: Mutex<Vec<Vec<ChatMessage>>>,
    }

    impl MockModel {
        fn new(mut replies: Vec<Result<ChatResponse, LlmError>>) -> Self {
            replies.reverse();
            Self {
                replies: Mutex::new(replies),
                seen: Mutex::new(vec![]),
            }
        }

        fn calls(&self) -> usize {
            self.seen.lock().unwrap().len()
        }

        fn last_seen(&self) -> Vec<ChatMessage> {
            self.seen
                .lock()
                .unwrap()
                .last()
                .cloned()
                .unwrap_or_default()
        }
    }

    impl ChatModel for MockModel {
        async fn chat(
            &self,
            messages: &[ChatMessage],
            _tools: &Value,
        ) -> Result<ChatResponse, LlmError> {
            self.seen.lock().unwrap().push(messages.to_vec());
            self.replies
                .lock()
                .unwrap()
                .pop()
                .unwrap_or_else(|| Ok(text_reply("fim")))
        }
    }

    struct MockExec {
        tasks: Vec<Value>,
        received: Mutex<Vec<Value>>,
    }

    impl MockExec {
        fn new(tasks: Vec<Value>) -> Self {
            Self {
                tasks,
                received: Mutex::new(vec![]),
            }
        }

        fn received(&self) -> Vec<Value> {
            self.received.lock().unwrap().clone()
        }
    }

    impl ToolExecutor for MockExec {
        fn list(&self, date: &str) -> Value {
            tasks_on(&self.tasks, date)
        }

        async fn apply(&self, cmd: Value) -> Option<Value> {
            self.received.lock().unwrap().push(cmd.clone());
            if cmd["taskId"] == "nao-existe" {
                Some(
                    json!({ "applied": [], "rejected": [{ "cmd": cmd, "reason": "tarefa não encontrada" }] }),
                )
            } else {
                Some(json!({ "applied": [cmd], "rejected": [] }))
            }
        }
    }

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 8).unwrap()
    }

    fn call(id: &str, name: &str, args: &str) -> ToolCall {
        ToolCall {
            id: id.into(),
            kind: "function".into(),
            function: FunctionCall {
                name: name.into(),
                arguments: args.into(),
            },
        }
    }

    fn tool_reply(calls: Vec<ToolCall>) -> ChatResponse {
        ChatResponse {
            message: ChatMessage {
                role: "assistant".into(),
                content: None,
                tool_calls: Some(calls),
                tool_call_id: None,
            },
            usage: Some(Usage {
                prompt_tokens: 100,
                completion_tokens: 10,
                cost: Some(0.25),
            }),
        }
    }

    fn text_reply(text: &str) -> ChatResponse {
        ChatResponse {
            message: ChatMessage {
                role: "assistant".into(),
                content: Some(text.into()),
                tool_calls: None,
                tool_call_id: None,
            },
            usage: None,
        }
    }

    fn block_on<F: Future>(f: F) -> F::Output {
        tauri::async_runtime::block_on(f)
    }

    #[test]
    fn uma_tool_vira_comando_com_data() {
        let model = MockModel::new(vec![
            Ok(tool_reply(vec![call(
                "c1",
                "add_task",
                r#"{"text":"pão","day":"tomorrow"}"#,
            )])),
            Ok(text_reply("Anotei pão para amanhã.")),
        ]);
        let exec = MockExec::new(vec![]);
        let out = block_on(run(&model, &exec, &[], "amanhã comprar pão", day()));

        assert_eq!(
            exec.received(),
            [json!({ "type": "add_task", "text": "pão", "date": "2026-12-09" })]
        );
        assert_eq!(out.rounds, 2);
        assert_eq!(out.reply(), "Anotei pão para amanhã.");
        assert_eq!((out.tokens_in, out.tokens_out), (100, 10));
        let seen = model.last_seen();
        let tool_msg = seen.last().unwrap();
        assert_eq!(tool_msg.role, "tool");
        assert_eq!(tool_msg.tool_call_id.as_deref(), Some("c1"));
        assert_eq!(tool_msg.content.as_deref(), Some("✓ aplicada"));
    }

    #[test]
    fn varias_tools_numa_resposta_geram_uma_mensagem_por_chamada() {
        let model = MockModel::new(vec![
            Ok(tool_reply(vec![
                call("a", "add_task", r#"{"text":"pão","day":"today"}"#),
                call("b", "add_task", r#"{"text":"banco","day":"tomorrow"}"#),
                call("c", "complete_task", r#"{"task_id":"nao-existe"}"#),
            ])),
            Ok(text_reply("ok")),
        ]);
        let exec = MockExec::new(vec![]);
        let out = block_on(run(&model, &exec, &[], "msg", day()));

        assert_eq!(exec.received().len(), 3);
        assert_eq!(out.applied.len(), 2);
        assert_eq!(out.rejected.len(), 1);
        let seen = model.last_seen();
        let tool_msgs: Vec<_> = seen.iter().filter(|m| m.role == "tool").collect();
        assert_eq!(tool_msgs.len(), 3);
        assert_eq!(
            tool_msgs[2].content.as_deref(),
            Some("✗ recusada: tarefa não encontrada")
        );
        assert!(seen.iter().any(|m| m.tool_calls.is_some()));
    }

    #[test]
    fn argumentos_malformados_voltam_como_erro_para_o_modelo() {
        let model = MockModel::new(vec![
            Ok(tool_reply(vec![
                call("a", "add_task", "{texto quebrado"),
                call("b", "add_task", r#"{"text":"pão","day":"sexta"}"#),
                call("c", "complete_task", r#"{}"#),
            ])),
            Ok(text_reply("Não consegui.")),
        ]);
        let exec = MockExec::new(vec![]);
        let out = block_on(run(&model, &exec, &[], "msg", day()));

        assert!(exec.received().is_empty());
        assert!(out.error.is_none());
        let contents: Vec<String> = model
            .last_seen()
            .iter()
            .filter(|m| m.role == "tool")
            .map(|m| m.content.clone().unwrap())
            .collect();
        assert!(contents[0].starts_with("✗ argumentos inválidos"));
        assert!(contents[1].contains("today"));
        assert!(contents[2].contains("task_id"));
    }

    #[test]
    fn tool_inexistente_nao_e_executada() {
        let model = MockModel::new(vec![
            Ok(tool_reply(vec![call(
                "a",
                "delete_task",
                r#"{"task_id":"x"}"#,
            )])),
            Ok(text_reply("Não posso apagar.")),
        ]);
        let exec = MockExec::new(vec![]);
        block_on(run(&model, &exec, &[], "apaga tudo", day()));

        assert!(exec.received().is_empty());
        let seen = model.last_seen();
        assert_eq!(
            seen.last().unwrap().content.as_deref(),
            Some("✗ ferramenta desconhecida: delete_task")
        );
    }

    #[test]
    fn list_tasks_responde_no_rust_sem_dispatch() {
        let tasks = vec![
            json!({ "id": "t2", "text": "b", "date": "2026-12-08", "status": "todo", "order": 2 }),
            json!({ "id": "t1", "text": "a", "date": "2026-12-08", "status": "done", "order": 1,
                    "subtasks": [{ "id": "s1", "text": "x", "done": false, "order": 0 }] }),
            json!({ "id": "t3", "text": "c", "date": "2026-12-09", "status": "todo", "order": 1 }),
        ];
        let model = MockModel::new(vec![
            Ok(tool_reply(vec![call(
                "a",
                "list_tasks",
                r#"{"day":"today"}"#,
            )])),
            Ok(text_reply("ok")),
        ]);
        let exec = MockExec::new(tasks);
        block_on(run(&model, &exec, &[], "o que tenho hoje?", day()));

        assert!(exec.received().is_empty());
        let listed: Value = serde_json::from_str(
            model
                .last_seen()
                .last()
                .unwrap()
                .content
                .as_deref()
                .unwrap(),
        )
        .unwrap();
        assert_eq!(
            listed,
            json!([
                { "id": "t1", "text": "a", "status": "done", "has_note": false, "subtasks": [{ "id": "s1", "text": "x", "done": false, "status": "todo" }] },
                { "id": "t2", "text": "b", "status": "todo", "has_note": false, "subtasks": [] }
            ])
        );
    }

    #[test]
    fn leitura_traz_status_dos_passos_sem_o_texto_da_nota() {
        let tasks = [json!({
            "id": "t1", "text": "a", "date": "2026-12-08", "status": "doing", "order": 1,
            "note": { "doc": { "type": "doc" }, "text": "segredo da nota", "updatedAt": "x" },
            "subtasks": [
                { "id": "s1", "text": "x", "done": true, "order": 1 },
                { "id": "s2", "text": "y", "done": false, "doing": true, "order": 2 },
                { "id": "s3", "text": "z", "done": false, "order": 3 }
            ]
        })];
        let listed = tasks_on(&tasks, "2026-12-08");
        let statuses: Vec<_> = listed[0]["subtasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["status"].as_str().unwrap())
            .collect();
        assert_eq!(statuses, ["done", "doing", "todo"]);
        assert_eq!(listed[0]["has_note"], true);
        assert!(!listed.to_string().contains("segredo"));
    }

    #[test]
    fn para_no_limite_de_rodadas() {
        let replies = (0..10)
            .map(|i| {
                Ok(tool_reply(vec![call(
                    &i.to_string(),
                    "list_tasks",
                    r#"{"day":"today"}"#,
                )]))
            })
            .collect();
        let model = MockModel::new(replies);
        let exec = MockExec::new(vec![]);
        let out = block_on(run(&model, &exec, &[], "msg", day()));

        assert_eq!(model.calls(), MAX_ROUNDS as usize);
        assert!(out.exhausted);
        assert!(out.needs_fallback());
    }

    #[test]
    fn limite_com_acao_aplicada_nao_usa_fallback() {
        let mut replies = vec![Ok(tool_reply(vec![call(
            "a",
            "add_task",
            r#"{"text":"pão","day":"today"}"#,
        )]))];
        replies.extend((0..10).map(|_| {
            Ok(tool_reply(vec![call(
                "l",
                "list_tasks",
                r#"{"day":"today"}"#,
            )]))
        }));
        let model = MockModel::new(replies);
        let exec = MockExec::new(vec![]);
        let out = block_on(run(
            &model,
            &exec,
            &[],
            "msg",
            chrono::Local::now().date_naive(),
        ));

        assert!(out.exhausted);
        assert!(!out.needs_fallback());
        assert_eq!(out.reply(), "✓ pão");
    }

    #[test]
    fn erro_do_provedor_pede_fallback() {
        let model = MockModel::new(vec![Err(LlmError::Auth)]);
        let exec = MockExec::new(vec![]);
        let out = block_on(run(&model, &exec, &[], "msg", day()));

        assert_eq!(out.error, Some(LlmError::Auth));
        assert!(out.needs_fallback());
        assert!(exec.received().is_empty());
    }

    #[test]
    fn resposta_sem_tools_e_sem_texto_resume_o_resultado() {
        let model = MockModel::new(vec![Ok(text_reply("Oi! Me diga suas tarefas."))]);
        let exec = MockExec::new(vec![]);
        let out = block_on(run(&model, &exec, &[], "oi", day()));
        assert!(!out.needs_fallback());
        assert_eq!(out.reply(), "Oi! Me diga suas tarefas.");

        let empty = Outcome::default();
        assert_eq!(empty.reply(), "Nada foi adicionado.");
    }

    fn ritual_history() -> Vec<ChatMessage> {
        vec![ChatMessage::assistant(
            "Hoje: 1/4 feitas ✓\nFicaram:\n1. Estudar ED (1/3 passos)\n2. Responder e-mail\n3. Lavar roupa\nAmanhã já tem: Academia\n[referência: 1 → id t1; 2 → id t2; 3 → id t3]",
        )]
    }

    fn moves(exec: &MockExec) -> Vec<String> {
        exec.received()
            .iter()
            .filter(|c| c["type"] == "move_task")
            .map(|c| {
                format!(
                    "{}→{}",
                    c["taskId"].as_str().unwrap(),
                    c["date"].as_str().unwrap()
                )
            })
            .collect()
    }

    fn ritual_turn(
        replies: Vec<Result<ChatResponse, LlmError>>,
        message: &str,
    ) -> (MockModel, MockExec, Outcome) {
        let model = MockModel::new(replies);
        let exec = MockExec::new(vec![]);
        let out = block_on(run(&model, &exec, &ritual_history(), message, day()));
        (model, exec, out)
    }

    #[test]
    fn historico_vai_entre_o_system_prompt_e_a_mensagem_nova() {
        let (model, _, _) = ritual_turn(vec![Ok(text_reply("ok"))], "só a primeira");
        let seen = model.last_seen();
        let roles: Vec<&str> = seen.iter().map(|m| m.role.as_str()).collect();
        assert_eq!(roles, ["system", "assistant", "user"]);
        assert!(seen[1].content.as_deref().unwrap().contains("1 → id t1"));
        assert_eq!(seen[2].content.as_deref(), Some("só a primeira"));
    }

    #[test]
    fn ritual_so_a_primeira() {
        let (_, exec, out) = ritual_turn(
            vec![
                Ok(tool_reply(vec![call(
                    "a",
                    "move_task",
                    r#"{"task_id":"t1","day":"tomorrow"}"#,
                )])),
                Ok(text_reply("Levei \"Estudar ED\" para amanhã.")),
            ],
            "só a primeira",
        );
        assert_eq!(moves(&exec), ["t1→2026-12-09"]);
        assert_eq!(out.reply(), "Levei \"Estudar ED\" para amanhã.");
    }

    #[test]
    fn ritual_todas_menos_a_segunda() {
        let (_, exec, _) = ritual_turn(
            vec![
                Ok(tool_reply(vec![
                    call("a", "move_task", r#"{"task_id":"t1","day":"tomorrow"}"#),
                    call("b", "move_task", r#"{"task_id":"t3","day":"tomorrow"}"#),
                ])),
                Ok(text_reply("Levei 2.")),
            ],
            "todas menos a 2",
        );
        assert_eq!(moves(&exec), ["t1→2026-12-09", "t3→2026-12-09"]);
    }

    #[test]
    fn ritual_nenhuma_nao_move_nada() {
        let (_, exec, out) = ritual_turn(vec![Ok(text_reply("Combinado, nada muda."))], "nenhuma");
        assert!(exec.received().is_empty());
        assert!(!out.needs_fallback());
    }

    #[test]
    fn ritual_leva_tudo_e_adiciona_tarefa() {
        let (_, exec, _) = ritual_turn(
            vec![
                Ok(tool_reply(vec![
                    call("a", "move_task", r#"{"task_id":"t1","day":"tomorrow"}"#),
                    call("b", "move_task", r#"{"task_id":"t2","day":"tomorrow"}"#),
                    call("c", "move_task", r#"{"task_id":"t3","day":"tomorrow"}"#),
                    call("d", "add_task", r#"{"text":"academia","day":"tomorrow"}"#),
                ])),
                Ok(text_reply("Feito.")),
            ],
            "leva tudo e adiciona academia",
        );
        assert_eq!(moves(&exec).len(), 3);
        assert!(
            exec.received()
                .contains(&json!({ "type": "add_task", "text": "academia", "date": "2026-12-09" }))
        );
    }

    #[test]
    fn ritual_resposta_ambigua_vira_pergunta_sem_acao() {
        let (_, exec, out) = ritual_turn(
            vec![Ok(text_reply("Quais você quer levar? Me diga os números."))],
            "leva umas aí",
        );
        assert!(exec.received().is_empty());
        assert_eq!(out.reply(), "Quais você quer levar? Me diga os números.");
    }

    #[test]
    fn sem_historico_a_conversa_comeca_do_zero() {
        let model = MockModel::new(vec![Ok(text_reply("Qual tarefa?"))]);
        let exec = MockExec::new(vec![]);
        block_on(run(&model, &exec, &[], "só a primeira", day()));
        let roles: Vec<String> = model.last_seen().iter().map(|m| m.role.clone()).collect();
        assert_eq!(roles, ["system", "user"]);
    }

    #[test]
    fn custo_soma_as_rodadas_e_some_se_faltar_em_uma() {
        let list = || tool_reply(vec![call("a", "list_tasks", r#"{"day":"today"}"#)]);
        let mut priced = text_reply("fim");
        priced.usage = Some(Usage {
            prompt_tokens: 5,
            completion_tokens: 1,
            cost: Some(0.5),
        });
        let cost = |replies| {
            let out = block_on(run(
                &MockModel::new(replies),
                &MockExec::new(vec![]),
                &[],
                "oi",
                day(),
            ));
            LogEntry::from_outcome(&out, 0, 10).cost
        };
        assert_eq!(cost(vec![Ok(list()), Ok(list()), Ok(priced)]), Some(1.0));
        assert_eq!(cost(vec![Ok(list()), Ok(text_reply("fim"))]), None);
        assert_eq!(cost(vec![Err(LlmError::Timeout)]), None);
    }

    #[test]
    fn log_nao_tem_texto_da_mensagem_nem_dos_argumentos() {
        let secret_text = "consulta no dr fulano";
        let model = MockModel::new(vec![
            Ok(tool_reply(vec![call(
                "a",
                "add_task",
                &json!({ "text": secret_text, "day": "today" }).to_string(),
            )])),
            Ok(text_reply(&format!("Anotei {secret_text}."))),
        ]);
        let exec = MockExec::new(vec![]);
        let out = block_on(run(&model, &exec, &[], secret_text, day()));
        let entry = LogEntry::from_outcome(&out, 0, 10);
        let line = serde_json::to_string(&entry).unwrap();

        assert!(!line.contains("fulano"));
        assert!(line.contains("\"tools\":[\"add_task\"]"));
        assert!(line.contains("\"applied\":1"));
    }

    #[test]
    fn log_descarta_linhas_com_mais_de_7_dias() {
        let dir = std::env::temp_dir().join(format!("confereai-log-{}", std::process::id()));
        let path = dir.join(LOG_FILE);
        let _ = fs::remove_file(&path);
        let now = 100 * LOG_RETENTION_MS;
        let old = LogEntry {
            ts: now - LOG_RETENTION_MS - 1,
            ..LogEntry::default()
        };
        let recent = LogEntry {
            ts: now - 1000,
            ..LogEntry::default()
        };
        append_log(&path, old.ts, &old).unwrap();
        append_log(&path, recent.ts, &recent).unwrap();
        append_log(
            &path,
            now,
            &LogEntry {
                ts: now,
                ..LogEntry::default()
            },
        )
        .unwrap();

        let content = fs::read_to_string(&path).unwrap();
        let ts: Vec<i64> = content
            .lines()
            .map(|l| {
                serde_json::from_str::<Value>(l).unwrap()["ts"]
                    .as_i64()
                    .unwrap()
            })
            .collect();
        assert_eq!(ts, [now - 1000, now]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn voz_com_ia_segue_o_caminho_do_texto() {
        let text = crate::voice::fakes::transcribe("Comprar pão amanhã.");
        let model = MockModel::new(vec![
            Ok(tool_reply(vec![call(
                "c1",
                "add_task",
                r#"{"text":"comprar pão","day":"tomorrow"}"#,
            )])),
            Ok(text_reply("Anotei.")),
        ]);
        let exec = MockExec::new(vec![]);
        block_on(run(&model, &exec, &[], &text, day()));
        assert_eq!(
            model.last_seen()[1].content.as_deref(),
            Some("Comprar pão amanhã.")
        );
        assert_eq!(
            exec.received(),
            [json!({ "type": "add_task", "text": "comprar pão", "date": "2026-12-09" })]
        );
    }

    #[test]
    fn voz_responde_o_ritual() {
        let text = crate::voice::fakes::transcribe("Só a primeira.");
        let (model, exec, _) = ritual_turn(
            vec![
                Ok(tool_reply(vec![call(
                    "a",
                    "move_task",
                    r#"{"task_id":"t1","day":"tomorrow"}"#,
                )])),
                Ok(text_reply("Levei.")),
            ],
            &text,
        );
        let seen = model.last_seen();
        assert!(seen[1].content.as_deref().unwrap().contains("1 → id t1"));
        assert_eq!(seen[2].content.as_deref(), Some("Só a primeira."));
        assert_eq!(moves(&exec), ["t1→2026-12-09"]);
    }
}
