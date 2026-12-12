use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_store::StoreExt;
use tokio::sync::oneshot;

use crate::agent::AGENT_EVENT;
use crate::secrets;
use crate::stt;
use crate::voice::{self, Clip};

const API: &str = "https://api.telegram.org";
const CONFIG_FILE: &str = "config.json";
const CONFIG_EVENT: &str = "agent://config";
const POLL_TIMEOUT: u64 = 30;
const RESULT_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Default)]
pub struct Pending {
    next: AtomicU64,
    waiting: Mutex<HashMap<u64, oneshot::Sender<Value>>>,
}

#[tauri::command]
pub fn agent_result(state: tauri::State<'_, Pending>, id: u64, result: Value) {
    if let Some(tx) = state.waiting.lock().unwrap().remove(&id) {
        let _ = tx.send(result);
    }
}

#[derive(Deserialize)]
struct Resp<T> {
    ok: bool,
    result: Option<T>,
    description: Option<String>,
}

#[derive(Deserialize)]
struct Update {
    update_id: i64,
    message: Option<Message>,
    callback_query: Option<CallbackQuery>,
}

#[derive(Deserialize)]
struct CallbackQuery {
    id: String,
    data: Option<String>,
    message: Option<CallbackMessage>,
}

#[derive(Deserialize)]
struct CallbackMessage {
    message_id: i64,
    chat: Chat,
}

#[derive(Deserialize)]
struct Message {
    chat: Chat,
    text: Option<String>,
    voice: Option<Clip>,
    audio: Option<Clip>,
}

#[derive(Deserialize)]
struct Chat {
    id: i64,
}

pub fn spawn_poller<R: Runtime>(app: AppHandle<R>) {
    app.manage(Pending::default());
    app.manage(crate::conversation::Conversations::default());
    tauri::async_runtime::spawn(async move {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(POLL_TIMEOUT + 10))
            .build()
            .expect("cliente http");
        let mut backoff = 5;
        loop {
            let token = match (agent_enabled(&app), secrets::bot_token()) {
                (true, Some(t)) => t,
                _ => {
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    continue;
                }
            };
            match poll_once(&app, &http, &token).await {
                Ok(()) => backoff = 5,
                Err(e) => {
                    eprintln!("[telegram] {e}");
                    tokio::time::sleep(Duration::from_secs(backoff)).await;
                    backoff = (backoff * 2).min(60);
                }
            }
        }
    });
}

async fn poll_once<R: Runtime>(
    app: &AppHandle<R>,
    http: &reqwest::Client,
    token: &str,
) -> Result<(), String> {
    let offset = read_offset(app);
    let updates: Vec<Update> = call(
        http,
        token,
        "getUpdates",
        json!({ "offset": offset, "timeout": POLL_TIMEOUT, "allowed_updates": ["message", "callback_query"] }),
    )
    .await?;

    for u in updates {
        write_offset(app, u.update_id + 1);
        if let Some(msg) = u.message {
            handle_message(app, http, token, msg).await;
        }
        if let Some(cb) = u.callback_query {
            handle_callback(app, http, token, cb).await;
        }
    }
    Ok(())
}

// Só o primeiro chat que mandar /start fica autorizado; mensagens de outros chats são ignoradas.
async fn handle_message<R: Runtime>(
    app: &AppHandle<R>,
    http: &reqwest::Client,
    token: &str,
    msg: Message,
) {
    let chat = msg.chat.id.to_string();
    let text = msg.text.unwrap_or_default();
    let authorized = config_value(app, "chatId").and_then(|v| v.as_str().map(String::from));

    match authorized {
        None if text.trim().starts_with("/start") => {
            set_config_value(app, "chatId", json!(chat));
            let _ = app.emit(CONFIG_EVENT, ());
            send(http, token, &chat, "Pronto! Este chat está autorizado. Me mande suas tarefas, uma por linha. Use \"amanhã:\" no começo da linha para agendar para amanhã. /hoje e /amanha listam as tarefas.").await;
            return;
        }
        Some(ref c) if *c == chat => {}
        _ => return,
    }

    if let Some(clip) = msg.voice.or(msg.audio) {
        return handle_voice(app, http, token, &chat, authorized.as_deref(), clip).await;
    }

    let command = text
        .trim()
        .split(['@', ' '])
        .next()
        .unwrap_or("")
        .to_lowercase();
    match command.as_str() {
        "/hoje" => return send(http, token, &chat, &list_day(app, 0)).await,
        "/amanha" | "/amanhã" => return send(http, token, &chat, &list_day(app, 1)).await,
        "/ritual" => {
            let today = chrono::Local::now().date_naive();
            crate::ritual::send_ritual(app, http, token, &chat, today, "manual").await;
            return;
        }
        c if c.starts_with('/') => return,
        _ => {}
    }
    respond_text(app, http, token, &chat, &text).await;
}

async fn respond_text<R: Runtime>(
    app: &AppHandle<R>,
    http: &reqwest::Client,
    token: &str,
    chat: &str,
    text: &str,
) {
    let cmds = to_commands(text);
    if cmds.is_empty() {
        send(http, token, chat, "Só entendo texto e áudio.").await;
        return;
    }

    let reply = if ai_enabled(app) {
        crate::agent_loop::reply(app, chat, text).await
    } else {
        match dispatch(app, cmds).await {
            Some(result) => format_reply(&result),
            None => "Não consegui falar com o app. A janela está aberta?".into(),
        }
    };
    send(http, token, chat, &reply).await;
}

async fn handle_voice<R: Runtime>(
    app: &AppHandle<R>,
    http: &reqwest::Client,
    token: &str,
    chat: &str,
    authorized: Option<&str>,
    clip: Clip,
) {
    let max = config_value(app, "voiceMaxSeconds")
        .and_then(|v| v.as_u64())
        .unwrap_or(voice::DEFAULT_MAX_SECONDS);
    let step = voice::voice_step(authorized, chat, &clip, stt::stt_ready(app), max);
    if let Some(reply) = voice::step_reply(&step) {
        send(http, token, chat, &reply).await;
        return;
    }
    if step != voice::Step::Fetch {
        return;
    }
    let started = Instant::now();
    let config = stt::stt_config(app);
    let files = voice::HttpFiles { http, token };
    let result = match &config {
        Ok(c) => voice::voice_text(&files, &stt::HttpTranscriber::new(c.clone()), &clip).await,
        Err(e) => voice::VoiceText {
            outcome: Err(voice::VoiceFailure::Transcribe(e.clone())),
            stt_ms: 0,
        },
    };
    match &result.outcome {
        Ok(text) => {
            send(http, token, chat, &voice::echo(text)).await;
            respond_text(app, http, token, chat, text).await;
        }
        Err(failure) => send(http, token, chat, failure.reply()).await,
    }
    let ts = chrono::Utc::now().timestamp_millis();
    let log = voice::AudioLog {
        provider: config.as_ref().ok().map(|c| c.provider.name()),
        model: config.as_ref().ok().map(|c| c.model.clone()),
        ..voice::AudioLog::new(&clip, &result, started.elapsed().as_millis() as u64, ts)
    };
    crate::agent_loop::log_event(app, ts, &log);
}

async fn handle_callback<R: Runtime>(
    app: &AppHandle<R>,
    http: &reqwest::Client,
    token: &str,
    cb: CallbackQuery,
) {
    let _ = call::<Value>(
        http,
        token,
        "answerCallbackQuery",
        json!({ "callback_query_id": cb.id }),
    )
    .await;
    let (Some(message), Some(data)) = (cb.message, cb.data) else {
        return;
    };
    let chat = message.chat.id.to_string();
    let authorized = config_value(app, "chatId").and_then(|v| v.as_str().map(String::from));
    if authorized.as_deref() != Some(chat.as_str()) {
        return;
    }
    crate::ritual::on_button(app, http, token, &chat, message.message_id, &data).await;
}

pub(crate) fn all_tasks<R: Runtime>(app: &AppHandle<R>) -> Vec<Value> {
    app.store("tasks.json")
        .ok()
        .and_then(|s| s.get("tasks"))
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

fn list_day<R: Runtime>(app: &AppHandle<R>, offset: u64) -> String {
    let day = chrono::Local::now().date_naive() + chrono::Days::new(offset);
    let key = day.format("%Y-%m-%d").to_string();
    let title = if offset == 0 { "Hoje" } else { "Amanhã" };

    let all = all_tasks(app);
    let mut tasks: Vec<&Value> = all
        .iter()
        .filter(|t| t["date"].as_str() == Some(key.as_str()))
        .collect();
    tasks.sort_by(|a, b| {
        a["order"]
            .as_f64()
            .unwrap_or(0.0)
            .total_cmp(&b["order"].as_f64().unwrap_or(0.0))
    });

    format_day(title, &tasks)
}

fn format_day(title: &str, tasks: &[&Value]) -> String {
    if tasks.is_empty() {
        return format!("{title}: nenhuma tarefa.");
    }
    let lines: Vec<String> = tasks
        .iter()
        .map(|t| {
            let mark = if t["status"].as_str() == Some("done") {
                "☑"
            } else {
                "☐"
            };
            let text = t["text"].as_str().unwrap_or("");
            match t["subtasks"].as_array().filter(|s| !s.is_empty()) {
                Some(subs) => {
                    let done = subs
                        .iter()
                        .filter(|s| s["done"].as_bool() == Some(true))
                        .count();
                    format!("{mark} {text} ({done}/{})", subs.len())
                }
                None => format!("{mark} {text}"),
            }
        })
        .collect();
    format!(
        "{title} ({})
{}",
        tasks.len(),
        lines.join(
            "
"
        )
    )
}

pub(crate) fn to_commands(text: &str) -> Vec<Value> {
    to_commands_on(text, chrono::Local::now().date_naive())
}

fn to_commands_on(text: &str, today: chrono::NaiveDate) -> Vec<Value> {
    let tomorrow = today.succ_opt().unwrap_or(today);
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let lower = line.to_lowercase();
            let (date, rest) = ["amanhã:", "amanha:"]
                .iter()
                .find(|p| lower.starts_with(*p))
                .map(|p| (tomorrow, line[p.len()..].trim()))
                .unwrap_or((today, line));
            (!rest.is_empty()).then(|| {
                json!({ "type": "add_task", "text": rest, "date": date.format("%Y-%m-%d").to_string() })
            })
        })
        .collect()
}

// As regras ficam no TypeScript (applyCommands). O Rust emite o evento e espera o resultado
// do React num canal oneshot para poder responder no Telegram.
pub(crate) async fn dispatch<R: Runtime>(app: &AppHandle<R>, cmds: Vec<Value>) -> Option<Value> {
    let pending = app.state::<Pending>();
    let id = pending.next.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = oneshot::channel();
    pending.waiting.lock().unwrap().insert(id, tx);

    if app
        .emit(AGENT_EVENT, json!({ "id": id, "cmds": cmds }))
        .is_err()
    {
        pending.waiting.lock().unwrap().remove(&id);
        return None;
    }
    let result = tokio::time::timeout(RESULT_TIMEOUT, rx).await.ok()?.ok();
    pending.waiting.lock().unwrap().remove(&id);
    result
}

pub(crate) fn format_reply(result: &Value) -> String {
    let empty = vec![];
    let applied = result["applied"].as_array().unwrap_or(&empty);
    let rejected = result["rejected"].as_array().unwrap_or(&empty);
    let mut lines: Vec<String> = applied
        .iter()
        .map(|c| match c["type"].as_str() {
            Some("complete_task") => "✓ tarefa concluída".to_string(),
            Some("complete_subtask") => "✓ passo concluído".to_string(),
            Some("move_task") => format!(
                "✓ tarefa movida para {}",
                if when(c).is_empty() {
                    "hoje"
                } else {
                    "amanhã"
                }
            ),
            _ => format!("✓ {}{}", c["text"].as_str().unwrap_or(""), when(c)),
        })
        .collect();
    lines.extend(rejected.iter().map(|r| {
        let text: String = r["cmd"]["text"]
            .as_str()
            .unwrap_or("")
            .chars()
            .take(40)
            .collect();
        format!(
            "✗ {} — {}",
            text,
            r["reason"].as_str().unwrap_or("recusada")
        )
    }));
    if lines.is_empty() {
        "Nada foi adicionado.".into()
    } else {
        lines.join("\n")
    }
}

fn when(cmd: &Value) -> &'static str {
    when_on(cmd, chrono::Local::now().date_naive())
}

fn when_on(cmd: &Value, today: chrono::NaiveDate) -> &'static str {
    let today = today.format("%Y-%m-%d").to_string();
    if cmd["date"].as_str() == Some(today.as_str()) {
        ""
    } else {
        " (amanhã)"
    }
}

pub(crate) async fn call<T: for<'de> Deserialize<'de>>(
    http: &reqwest::Client,
    token: &str,
    method: &str,
    body: Value,
) -> Result<T, String> {
    let url = format!("{API}/bot{token}/{method}");
    let resp: Resp<T> = http
        .post(url)
        .json(&body)
        .send()
        .await
        .map_err(|e| e.without_url().to_string())?
        .json()
        .await
        .map_err(|e| e.without_url().to_string())?;
    match (resp.ok, resp.result) {
        (true, Some(r)) => Ok(r),
        _ => Err(resp
            .description
            .unwrap_or_else(|| format!("{method} falhou"))),
    }
}

pub(crate) async fn send(http: &reqwest::Client, token: &str, chat: &str, text: &str) {
    send_with(http, token, chat, text, None).await;
}

pub(crate) async fn send_with(
    http: &reqwest::Client,
    token: &str,
    chat: &str,
    text: &str,
    reply_markup: Option<Value>,
) -> Option<i64> {
    let mut body = json!({ "chat_id": chat, "text": text });
    if let Some(markup) = reply_markup {
        body["reply_markup"] = markup;
    }
    match call::<Value>(http, token, "sendMessage", body).await {
        Ok(msg) => msg["message_id"].as_i64(),
        Err(e) => {
            eprintln!("[telegram] sendMessage: {e}");
            None
        }
    }
}

pub(crate) fn config_value<R: Runtime>(app: &AppHandle<R>, key: &str) -> Option<Value> {
    let store = app.store(CONFIG_FILE).ok()?;
    store
        .get("agent")?
        .get(key)
        .cloned()
        .filter(|v| !v.is_null())
}

pub(crate) fn set_config_value<R: Runtime>(app: &AppHandle<R>, key: &str, value: Value) {
    let Ok(store) = app.store(CONFIG_FILE) else {
        return;
    };
    let mut agent = store
        .get("agent")
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    agent[key] = value;
    store.set("agent", agent);
    let _ = store.save();
}

pub(crate) fn ai_enabled<R: Runtime>(app: &AppHandle<R>) -> bool {
    config_value(app, "aiEnabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

pub(crate) fn agent_enabled<R: Runtime>(app: &AppHandle<R>) -> bool {
    config_value(app, "agentEnabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

// O offset confirma ao Telegram o que já foi lido, para não reprocessar mensagens ao reabrir o app.
fn read_offset<R: Runtime>(app: &AppHandle<R>) -> i64 {
    app.store(CONFIG_FILE)
        .ok()
        .and_then(|s| s.get("telegramOffset"))
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
}

fn write_offset<R: Runtime>(app: &AppHandle<R>, offset: i64) {
    if let Ok(store) = app.store(CONFIG_FILE) {
        store.set("telegramOffset", json!(offset));
        let _ = store.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()
    }

    #[test]
    fn dia_vazio() {
        assert_eq!(format_day("Hoje", &[]), "Hoje: nenhuma tarefa.");
    }

    #[test]
    fn tarefas_sem_subtarefas() {
        let a = serde_json::json!({ "text": "pão", "status": "done" });
        let b = serde_json::json!({ "text": "leite", "status": "todo" });
        assert_eq!(
            format_day("Hoje", &[&a, &b]),
            "Hoje (2)
☑ pão
☐ leite"
        );
    }

    #[test]
    fn tarefa_com_subtarefas_mostra_progresso() {
        let t = serde_json::json!({
            "text": "mudança",
            "status": "doing",
            "subtasks": [{ "done": true }, { "done": false }, { "done": false }]
        });
        let empty = serde_json::json!({ "text": "x", "status": "todo", "subtasks": [] });
        assert_eq!(
            format_day("Amanhã", &[&t, &empty]),
            "Amanhã (2)
☐ mudança (1/3)
☐ x"
        );
    }

    #[test]
    fn linha_simples_vira_tarefa_de_hoje() {
        let cmds = to_commands_on("comprar pão", day());
        assert_eq!(
            cmds,
            vec![json!({ "type": "add_task", "text": "comprar pão", "date": "2026-12-31" })]
        );
    }

    #[test]
    fn prefixo_amanha_agenda_para_o_dia_seguinte() {
        for text in [
            "amanhã: ligar no banco",
            "Amanha:ligar no banco",
            "AMANHÃ:   ligar no banco  ",
        ] {
            let cmds = to_commands_on(text, day());
            assert_eq!(cmds.len(), 1, "{text}");
            assert_eq!(cmds[0]["date"], "2027-01-01");
            assert_eq!(cmds[0]["text"], "ligar no banco");
        }
    }

    #[test]
    fn varias_linhas_ignorando_vazias_e_espacos() {
        let cmds = to_commands_on(
            "  a  

   
amanhã: b
c",
            day(),
        );
        let texts: Vec<&str> = cmds.iter().map(|c| c["text"].as_str().unwrap()).collect();
        assert_eq!(texts, ["a", "b", "c"]);
        assert_eq!(cmds[1]["date"], "2027-01-01");
    }

    #[test]
    fn prefixo_sem_texto_e_ignorado() {
        assert!(to_commands_on("amanhã:   ", day()).is_empty());
        assert!(to_commands_on("", day()).is_empty());
    }

    #[test]
    fn when_marca_so_o_que_nao_e_hoje() {
        assert_eq!(when_on(&json!({ "date": "2026-12-31" }), day()), "");
        assert_eq!(
            when_on(&json!({ "date": "2027-01-01" }), day()),
            " (amanhã)"
        );
    }

    #[test]
    fn format_reply_lista_aplicadas_e_recusadas() {
        let today = chrono::Local::now()
            .date_naive()
            .format("%Y-%m-%d")
            .to_string();
        let result = json!({
            "applied": [{ "text": "pão", "date": today }],
            "rejected": [{ "cmd": { "text": "x".repeat(50) }, "reason": "texto passa de 280 caracteres" }],
        });
        let reply = format_reply(&result);
        assert_eq!(
            reply,
            format!(
                "✓ pão
✗ {} — texto passa de 280 caracteres",
                "x".repeat(40)
            )
        );
    }

    #[test]
    fn format_reply_descreve_comandos_sem_texto() {
        let today = chrono::Local::now().date_naive();
        let tomorrow = (today + chrono::Days::new(1))
            .format("%Y-%m-%d")
            .to_string();
        let result = json!({
            "applied": [
                { "type": "complete_task", "taskId": "a" },
                { "type": "move_task", "taskId": "b", "date": tomorrow }
            ],
            "rejected": []
        });
        assert_eq!(
            format_reply(&result),
            "✓ tarefa concluída
✓ tarefa movida para amanhã"
        );
    }

    #[test]
    fn format_reply_sem_nada() {
        assert_eq!(format_reply(&json!({})), "Nada foi adicionado.");
        assert_eq!(
            format_reply(&json!({ "rejected": [{ "cmd": null }] })),
            "✗  — recusada"
        );
    }

    #[test]
    fn voz_sem_ia_vai_para_o_parser() {
        let text = crate::voice::fakes::transcribe("Amanhã: comprar pão");
        assert_eq!(
            to_commands_on(&text, day()),
            [json!({ "type": "add_task", "text": "comprar pão", "date": "2027-01-01" })]
        );
        let text = crate::voice::fakes::transcribe("ligar pro banco");
        assert_eq!(
            to_commands_on(&text, day()),
            [json!({ "type": "add_task", "text": "ligar pro banco", "date": "2026-12-31" })]
        );
    }
}
