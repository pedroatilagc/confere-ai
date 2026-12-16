use std::collections::HashSet;
use std::sync::Mutex;
use std::time::Duration;

use chrono::{Datelike, Days, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, Weekday};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, Runtime};
use tokio::sync::Notify;

use crate::agent_loop::log_event;
use crate::conversation::Conversations;
use crate::llm::{ChatMessage, ChatModel, HttpModel, Usage};
use crate::{agent, commands, llm, secrets, telegram};

pub const DEFAULT_TIME: &str = "21:00";
const MAX_WAKE: Duration = Duration::from_secs(15 * 60);
const PENDING_WINDOW_DAYS: u64 = 6;
const HINT_WITH_BUTTONS: &str = "Use os botões ou mande \"amanhã: tarefa\" para planejar.";
const HINT_PLAN: &str = "Mande \"amanhã: tarefa\" para planejar.";
const CALLBACK_PREFIX: &str = "ritual";
const WEEKDAY_SHORT: [&str; 7] = ["seg", "ter", "qua", "qui", "sex", "sáb", "dom"];
const NOTE_CHARS: usize = 300;
const MAX_SUMMARY_CHARS: usize = 1000;
const RECOVERY_GRACE_MINUTES: i64 = 5;

#[derive(Clone, Debug, PartialEq)]
pub struct PendingItem {
    pub id: String,
    pub text: String,
    pub steps: Option<(usize, usize)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub done: usize,
    pub total: usize,
    pub pending: Vec<PendingItem>,
    pub tomorrow: Vec<String>,
    pub older_pending: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RitualSettings {
    pub enabled: bool,
    pub time: NaiveTime,
}

pub fn parse_time(value: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(value.trim(), "%H:%M").ok()
}

pub fn default_time() -> NaiveTime {
    parse_time(DEFAULT_TIME).expect("horário padrão válido")
}

fn key(day: NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}

fn on_day<'a>(tasks: &'a [Value], day: &str) -> Vec<&'a Value> {
    let mut list: Vec<&Value> = tasks.iter().filter(|t| t["date"] == day).collect();
    list.sort_by(|a, b| {
        a["order"]
            .as_f64()
            .unwrap_or(0.0)
            .total_cmp(&b["order"].as_f64().unwrap_or(0.0))
    });
    list
}

fn is_done(task: &Value) -> bool {
    task["status"] == "done"
}

fn steps(task: &Value) -> Option<(usize, usize)> {
    let subs = task["subtasks"].as_array().filter(|s| !s.is_empty())?;
    let done = subs.iter().filter(|s| s["done"] == true).count();
    Some((done, subs.len()))
}

pub fn summarize(tasks: &[Value], today: NaiveDate) -> Summary {
    let today_key = key(today);
    let tomorrow_key = key(today + Days::new(1));
    let oldest_key = key(today - Days::new(PENDING_WINDOW_DAYS));
    let todays = on_day(tasks, &today_key);
    Summary {
        done: todays.iter().filter(|t| is_done(t)).count(),
        total: todays.len(),
        pending: todays
            .iter()
            .filter(|t| !is_done(t))
            .map(|t| PendingItem {
                id: t["id"].as_str().unwrap_or("").to_string(),
                text: t["text"].as_str().unwrap_or("").to_string(),
                steps: steps(t),
            })
            .collect(),
        tomorrow: on_day(tasks, &tomorrow_key)
            .iter()
            .map(|t| t["text"].as_str().unwrap_or("").to_string())
            .collect(),
        older_pending: tasks
            .iter()
            .filter(|t| {
                let d = t["date"].as_str().unwrap_or("");
                d >= oldest_key.as_str() && d < today_key.as_str() && !is_done(t)
            })
            .count(),
    }
}

pub fn format_ritual(s: &Summary) -> String {
    if s.total == 0 && s.tomorrow.is_empty() {
        return "Dia livre hoje. Quer planejar amanhã?".into();
    }
    let mut lines = vec![if s.total == 0 {
        "Hoje: nenhuma tarefa.".to_string()
    } else {
        format!("Hoje: {}/{} feitas ✓", s.done, s.total)
    }];
    if !s.pending.is_empty() {
        lines.push("Ficaram:".into());
        lines.extend(s.pending.iter().enumerate().map(|(i, p)| match p.steps {
            Some((done, total)) => format!("{}. {} ({done}/{total} passos)", i + 1, p.text),
            None => format!("{}. {}", i + 1, p.text),
        }));
    } else if s.total > 0 {
        lines.push("Tudo feito hoje!".into());
    }
    lines.push(if s.tomorrow.is_empty() {
        "Amanhã ainda está vazio.".to_string()
    } else {
        format!("Amanhã já tem: {}", s.tomorrow.join(" · "))
    });
    if s.older_pending > 0 {
        lines.push(format!(
            "Mais {} em Pendentes dos últimos dias.",
            s.older_pending
        ));
    }
    lines.join("\n")
}

pub fn should_send_ritual(
    now: NaiveDateTime,
    settings: &RitualSettings,
    last_sent: Option<NaiveDate>,
    bot_ready: bool,
) -> bool {
    settings.enabled && bot_ready && now.time() >= settings.time && last_sent != Some(now.date())
}

pub fn next_wake(now: NaiveDateTime, settings: &RitualSettings) -> Duration {
    let today_at = now.date().and_time(settings.time);
    let target = if now < today_at {
        today_at
    } else {
        (now.date() + Days::new(1)).and_time(settings.time)
    };
    (target - now)
        .to_std()
        .unwrap_or(Duration::ZERO)
        .clamp(Duration::from_secs(1), MAX_WAKE)
}

pub fn move_all_commands(s: &Summary, tomorrow: NaiveDate) -> Vec<Value> {
    s.pending
        .iter()
        .map(|p| json!({ "type": "move_task", "taskId": p.id, "date": key(tomorrow) }))
        .collect()
}

pub fn compose(s: &Summary, ai_enabled: bool) -> (String, bool) {
    let buttons = !s.pending.is_empty();
    let mut text = format_ritual(s);
    if !ai_enabled {
        text.push_str("\n\n");
        text.push_str(if buttons {
            HINT_WITH_BUTTONS
        } else {
            HINT_PLAN
        });
    }
    (text, buttons)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Move,
    Keep,
}

pub fn callback_data(action: Action, day: NaiveDate) -> String {
    let name = match action {
        Action::Move => "move",
        Action::Keep => "keep",
    };
    format!("{CALLBACK_PREFIX}:{name}:{}", key(day))
}

pub fn parse_callback(data: &str) -> Option<(Action, NaiveDate)> {
    let mut parts = data.splitn(3, ':');
    if parts.next()? != CALLBACK_PREFIX {
        return None;
    }
    let action = match parts.next()? {
        "move" => Action::Move,
        "keep" => Action::Keep,
        _ => return None,
    };
    let day = NaiveDate::parse_from_str(parts.next()?, "%Y-%m-%d").ok()?;
    Some((action, day))
}

pub fn keyboard(day: NaiveDate) -> Value {
    json!({ "inline_keyboard": [[
        { "text": "Levar todas para amanhã", "callback_data": callback_data(Action::Move, day) },
        { "text": "Deixar como está", "callback_data": callback_data(Action::Keep, day) }
    ]] })
}

pub fn after_move_reply(s: &Summary, result: &Value) -> String {
    let text_of = |id: &str| {
        s.pending
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.text.clone())
            .unwrap_or_default()
    };
    let moved: Vec<String> = result["applied"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c["taskId"].as_str())
        .map(text_of)
        .collect();
    let rejected: Vec<String> = result["rejected"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            format!(
                "✗ {} — {}",
                text_of(r["cmd"]["taskId"].as_str().unwrap_or("")),
                r["reason"].as_str().unwrap_or("recusada")
            )
        })
        .collect();
    if moved.is_empty() && rejected.is_empty() {
        return "Nada pendente para levar.".into();
    }
    let mut lines = vec![];
    match moved.len() {
        0 => {}
        1 => lines.push(format!("Levei \"{}\" para amanhã.", moved[0])),
        n => lines.push(format!("Levei {n} tarefas para amanhã.")),
    }
    lines.extend(rejected);
    let tomorrow: Vec<String> = s.tomorrow.iter().cloned().chain(moved).collect();
    if !tomorrow.is_empty() {
        lines.push(format!("Amanhã: {}.", tomorrow.join(" · ")));
    }
    lines.join("\n")
}

pub fn history_text(text: &str, s: &Summary) -> String {
    if s.pending.is_empty() {
        return text.to_string();
    }
    let refs: Vec<String> = s
        .pending
        .iter()
        .enumerate()
        .map(|(i, p)| format!("{} → id {}", i + 1, p.id))
        .collect();
    format!("{text}\n[referência: {}]", refs.join("; "))
}

fn week(today: NaiveDate) -> Vec<NaiveDate> {
    (0..7).rev().map(|i| today - Days::new(i)).collect()
}

fn day_label(day: NaiveDate) -> String {
    format!(
        "{} {}",
        WEEKDAY_SHORT[day.weekday().num_days_from_monday() as usize],
        day.format("%d/%m")
    )
}

fn postponed(task: &Value) -> u64 {
    task["postponed"].as_u64().unwrap_or(0)
}

pub fn weekly_due(today: NaiveDate, settings: &RitualSettings, weekly_enabled: bool) -> bool {
    settings.enabled && weekly_enabled && today.weekday() == Weekday::Sun
}

pub fn weekly_summary(tasks: &[Value], today: NaiveDate) -> String {
    let days = week(today);
    let mut lines = vec![format!(
        "Resumo da semana ({} a {})",
        days[0].format("%d/%m"),
        today.format("%d/%m")
    )];
    let (mut done_all, mut total_all) = (0, 0);
    for day in &days {
        let list = on_day(tasks, &key(*day));
        let done = list.iter().filter(|t| is_done(t)).count();
        done_all += done;
        total_all += list.len();
        lines.push(if list.is_empty() {
            format!("{}: sem tarefas", day_label(*day))
        } else {
            format!("{}: {done}/{}", day_label(*day), list.len())
        });
    }
    lines.push(format!("Total: {done_all}/{total_all} feitas"));
    let first = key(days[0]);
    let mut delayed: Vec<&Value> = tasks
        .iter()
        .filter(|t| t["date"].as_str().unwrap_or("") >= first.as_str() && postponed(t) > 0)
        .collect();
    delayed.sort_by(|a, b| {
        postponed(b)
            .cmp(&postponed(a))
            .then_with(|| a["text"].as_str().cmp(&b["text"].as_str()))
    });
    if !delayed.is_empty() {
        let names: Vec<String> = delayed
            .iter()
            .take(3)
            .map(|t| format!("{} ({}x)", t["text"].as_str().unwrap_or(""), postponed(t)))
            .collect();
        lines.push(format!("Mais adiadas: {}", names.join(", ")));
    }
    lines.join("\n")
}

pub fn weekly_material(tasks: &[Value], today: NaiveDate) -> String {
    let mut out = vec![];
    for day in week(today) {
        let list = on_day(tasks, &key(day));
        if list.is_empty() {
            continue;
        }
        out.push(format!("{} ({})", key(day), day_label(day)));
        for t in list {
            let mut line = format!(
                "- [{}] {}",
                if is_done(t) { "feita" } else { "não feita" },
                t["text"].as_str().unwrap_or("")
            );
            if let Some(subs) = t["subtasks"].as_array().filter(|s| !s.is_empty()) {
                let names: Vec<String> = subs
                    .iter()
                    .map(|s| {
                        let mark = if s["done"] == true { "✓" } else { "✗" };
                        format!("{} {mark}", s["text"].as_str().unwrap_or(""))
                    })
                    .collect();
                line.push_str(&format!(" | passos: {}", names.join(", ")));
            }
            if postponed(t) > 0 {
                line.push_str(&format!(" | adiada {}x", postponed(t)));
            }
            if let Some(note) = t["note"]["text"].as_str().filter(|n| !n.trim().is_empty()) {
                let note: String = note.split_whitespace().collect::<Vec<_>>().join(" ");
                let note: String = note.chars().take(NOTE_CHARS).collect();
                line.push_str(&format!(" | nota: {note}"));
            }
            out.push(line);
        }
    }
    if out.is_empty() {
        "Nenhuma tarefa nos últimos 7 dias.".into()
    } else {
        out.join("\n")
    }
}

#[derive(Debug, PartialEq)]
pub struct Weekly {
    pub text: String,
    pub source: &'static str,
    pub error_kind: Option<&'static str>,
    pub usage: Option<Usage>,
}

pub async fn weekly_message<M: ChatModel>(
    model: Option<&M>,
    tasks: &[Value],
    today: NaiveDate,
) -> Weekly {
    let fallback = |error_kind| Weekly {
        text: weekly_summary(tasks, today),
        source: "deterministic",
        error_kind,
        usage: None,
    };
    let Some(model) = model else {
        return fallback(None);
    };
    let messages = [
        ChatMessage::system(agent::WEEKLY_SUMMARY_PROMPT),
        ChatMessage::user(weekly_material(tasks, today)),
    ];
    match model.chat(&messages, &json!([])).await {
        Ok(resp) => match resp.message.content.as_deref().map(str::trim) {
            Some(text) if !text.is_empty() => {
                let text: String = text.chars().take(MAX_SUMMARY_CHARS).collect();
                Weekly {
                    text: format!("Resumo da semana\n{text}"),
                    source: "ai",
                    error_kind: None,
                    usage: resp.usage,
                }
            }
            _ => Weekly {
                usage: resp.usage,
                ..fallback(Some("empty"))
            },
        },
        Err(e) => fallback(Some(e.kind())),
    }
}

pub fn scheduled_status(now: NaiveDateTime, time: NaiveTime) -> &'static str {
    if now.time() - time > TimeDelta::minutes(RECOVERY_GRACE_MINUTES) {
        "recovered"
    } else {
        "sent"
    }
}

pub fn moved_count(result: &Value) -> usize {
    result["applied"].as_array().map_or(0, Vec::len)
}

#[derive(Debug, Serialize)]
pub struct RitualLog {
    pub ts: i64,
    pub kind: &'static str,
    pub status: &'static str,
    pub reason: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct ButtonLog {
    pub ts: i64,
    pub kind: &'static str,
    pub action: &'static str,
    pub moved: usize,
}

#[derive(Debug, Serialize)]
pub struct WeeklyLog {
    pub ts: i64,
    pub kind: &'static str,
    pub source: &'static str,
    pub error_kind: Option<&'static str>,
    pub provider: Option<&'static str>,
    pub model: Option<String>,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub cost: Option<f64>,
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn log_ritual<R: Runtime>(app: &AppHandle<R>, status: &'static str, reason: Option<&'static str>) {
    let ts = now_ms();
    log_event(
        app,
        ts,
        &RitualLog {
            ts,
            kind: "ritual",
            status,
            reason,
        },
    );
}

fn log_button<R: Runtime>(app: &AppHandle<R>, action: &'static str, moved: usize) {
    let ts = now_ms();
    log_event(
        app,
        ts,
        &ButtonLog {
            ts,
            kind: "button",
            action,
            moved,
        },
    );
}

fn flag<R: Runtime>(app: &AppHandle<R>, name: &str, default: bool) -> bool {
    telegram::config_value(app, name)
        .and_then(|v| v.as_bool())
        .unwrap_or(default)
}

async fn send_weekly<R: Runtime>(
    app: &AppHandle<R>,
    http: &reqwest::Client,
    token: &str,
    chat: &str,
    today: NaiveDate,
) {
    if !weekly_due(today, &settings(app), flag(app, "weeklySummary", true)) {
        return;
    }
    let tasks = commands::all_tasks(app);
    let use_ai = flag(app, "weeklySummaryAi", false) && telegram::ai_enabled(app);
    let mut used = (None, None);
    let weekly = match llm::model_config(app) {
        Ok(config) if use_ai => {
            used = (Some(config.provider.name()), Some(config.model.clone()));
            weekly_message(Some(&HttpModel::new(config)), &tasks, today).await
        }
        Ok(_) => weekly_message::<HttpModel>(None, &tasks, today).await,
        Err(e) if use_ai => Weekly {
            error_kind: Some(e.kind()),
            ..weekly_message::<HttpModel>(None, &tasks, today).await
        },
        Err(_) => weekly_message::<HttpModel>(None, &tasks, today).await,
    };
    telegram::send(http, token, chat, &weekly.text).await;
    let usage = weekly.usage.unwrap_or_default();
    let (provider, model) = used;
    let ts = now_ms();
    log_event(
        app,
        ts,
        &WeeklyLog {
            ts,
            kind: "weekly",
            source: weekly.source,
            error_kind: weekly.error_kind,
            provider,
            model,
            tokens_in: usage.prompt_tokens,
            tokens_out: usage.completion_tokens,
            cost: usage.cost,
        },
    );
}

#[derive(Default)]
pub struct RitualState {
    wake: Notify,
    handled: Mutex<HashSet<i64>>,
}

fn settings<R: Runtime>(app: &AppHandle<R>) -> RitualSettings {
    RitualSettings {
        enabled: telegram::config_value(app, "ritualEnabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        time: telegram::config_value(app, "ritualTime")
            .and_then(|v| v.as_str().and_then(parse_time))
            .unwrap_or_else(default_time),
    }
}

fn last_sent<R: Runtime>(app: &AppHandle<R>) -> Option<NaiveDate> {
    telegram::config_value(app, "ritualLastSent")
        .and_then(|v| v.as_str().map(String::from))
        .and_then(|v| NaiveDate::parse_from_str(&v, "%Y-%m-%d").ok())
}

fn chat_id<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    telegram::config_value(app, "chatId").and_then(|v| v.as_str().map(String::from))
}

fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .expect("cliente http")
}

pub async fn send_ritual<R: Runtime>(
    app: &AppHandle<R>,
    http: &reqwest::Client,
    token: &str,
    chat: &str,
    today: NaiveDate,
    status: &'static str,
) -> bool {
    let summary = summarize(&commands::all_tasks(app), today);
    let (text, buttons) = compose(&summary, telegram::ai_enabled(app));
    let sent = telegram::send_with(http, token, chat, &text, buttons.then(|| keyboard(today)))
        .await
        .is_some();
    if sent {
        log_ritual(app, status, None);
        remember(app, chat, history_text(&text, &summary));
        send_weekly(app, http, token, chat, today).await;
    } else {
        log_ritual(app, "skipped", Some("send_failed"));
    }
    sent
}

fn remember<R: Runtime>(app: &AppHandle<R>, chat: &str, text: String) {
    app.state::<Conversations>().push(
        chat,
        [ChatMessage::assistant(text)],
        std::time::Instant::now(),
    );
}

pub fn spawn_scheduler<R: Runtime>(app: AppHandle<R>) {
    app.manage(RitualState::default());
    tauri::async_runtime::spawn(async move {
        let http = http_client();
        loop {
            let now = chrono::Local::now().naive_local();
            let config = settings(&app);
            let ready = telegram::agent_enabled(&app) && chat_id(&app).is_some();
            if should_send_ritual(now, &config, last_sent(&app), ready) {
                match (secrets::bot_token(), chat_id(&app)) {
                    (Some(token), Some(chat)) => {
                        let status = scheduled_status(now, config.time);
                        if send_ritual(&app, &http, &token, &chat, now.date(), status).await {
                            telegram::set_config_value(
                                &app,
                                "ritualLastSent",
                                json!(key(now.date())),
                            );
                        }
                    }
                    _ => log_ritual(&app, "skipped", Some("no_token")),
                }
            }
            let wait = next_wake(chrono::Local::now().naive_local(), &config);
            let state = app.state::<RitualState>();
            let _ = tokio::time::timeout(wait, state.wake.notified()).await;
        }
    });
}

pub async fn on_button<R: Runtime>(
    app: &AppHandle<R>,
    http: &reqwest::Client,
    token: &str,
    chat: &str,
    message_id: i64,
    data: &str,
) {
    if !app
        .state::<RitualState>()
        .handled
        .lock()
        .unwrap()
        .insert(message_id)
    {
        return;
    }
    let _ = telegram::call::<Value>(
        http,
        token,
        "editMessageReplyMarkup",
        json!({ "chat_id": chat, "message_id": message_id, "reply_markup": { "inline_keyboard": [] } }),
    )
    .await;
    let today = chrono::Local::now().date_naive();
    let reply = match parse_callback(data) {
        None => return,
        Some((_, day)) if day != today => {
            log_button(app, "expired", 0);
            "Esse ritual já passou. Mande /ritual para ver o de hoje.".to_string()
        }
        Some((Action::Keep, _)) => {
            log_button(app, "keep", 0);
            "Combinado, até amanhã.".to_string()
        }
        Some((Action::Move, _)) => {
            let summary = summarize(&commands::all_tasks(app), today);
            let cmds = move_all_commands(&summary, today + Days::new(1));
            if cmds.is_empty() {
                log_button(app, "move", 0);
                "Nada pendente para levar.".to_string()
            } else {
                match commands::dispatch(app, cmds, commands::Origin::Telegram).await {
                    Some(result) => {
                        log_button(app, "move", moved_count(&result));
                        after_move_reply(&summary, &result)
                    }
                    None => {
                        log_button(app, "move", 0);
                        "Não consegui falar com o app. A janela está aberta?".to_string()
                    }
                }
            }
        }
    };
    telegram::send(http, token, chat, &reply).await;
    remember(app, chat, reply);
}

#[tauri::command]
pub fn ritual_reschedule(state: tauri::State<'_, RitualState>) {
    state.wake.notify_one();
}

#[tauri::command]
pub async fn ritual_send_now<R: Runtime>(app: AppHandle<R>) -> Result<(), String> {
    let token = secrets::bot_token().ok_or("token do bot não configurado")?;
    let chat = chat_id(&app).ok_or("nenhum chat autorizado: mande /start ao bot")?;
    let today = chrono::Local::now().date_naive();
    if send_ritual(&app, &http_client(), &token, &chat, today, "manual").await {
        Ok(())
    } else {
        Err("não consegui enviar a mensagem ao Telegram".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
    }

    fn at(d: u32, h: u32, m: u32) -> NaiveDateTime {
        day(d).and_hms_opt(h, m, 0).unwrap()
    }

    fn on(time: &str) -> RitualSettings {
        RitualSettings {
            enabled: true,
            time: parse_time(time).unwrap(),
        }
    }

    fn task(id: &str, date: &str, status: &str, order: f64) -> Value {
        json!({ "id": id, "text": format!("tarefa {id}"), "date": date, "status": status, "order": order })
    }

    fn board() -> Vec<Value> {
        let mut with_steps = task("b", "2026-12-10", "doing", 2.0);
        with_steps["subtasks"] = json!([{ "done": true }, { "done": false }, { "done": false }]);
        vec![
            task("a", "2026-12-10", "done", 1.0),
            with_steps,
            task("c", "2026-12-10", "todo", 3.0),
            task("d", "2026-12-11", "todo", 1.0),
            task("velha", "2026-12-05", "todo", 1.0),
            task("velha-feita", "2026-12-06", "done", 1.0),
            task("fora-da-janela", "2026-12-01", "todo", 1.0),
        ]
    }

    #[test]
    fn resumo_conta_hoje_amanha_e_pendencias_antigas() {
        let s = summarize(&board(), day(10));
        assert_eq!((s.done, s.total), (1, 3));
        assert_eq!(
            s.pending.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            ["b", "c"]
        );
        assert_eq!(s.pending[0].steps, Some((1, 3)));
        assert_eq!(s.pending[1].steps, None);
        assert_eq!(s.tomorrow, ["tarefa d"]);
        assert_eq!(s.older_pending, 1);
    }

    #[test]
    fn mensagem_numera_pendencias_com_passos() {
        let text = format_ritual(&summarize(&board(), day(10)));
        assert_eq!(
            text,
            "Hoje: 1/3 feitas ✓\nFicaram:\n1. tarefa b (1/3 passos)\n2. tarefa c\nAmanhã já tem: tarefa d\nMais 1 em Pendentes dos últimos dias."
        );
    }

    #[test]
    fn dia_vazio_tem_mensagem_curta() {
        let s = summarize(&[], day(10));
        assert_eq!(format_ritual(&s), "Dia livre hoje. Quer planejar amanhã?");
    }

    #[test]
    fn tudo_feito_e_amanha_vazio() {
        let tasks = vec![task("a", "2026-12-10", "done", 1.0)];
        assert_eq!(
            format_ritual(&summarize(&tasks, day(10))),
            "Hoje: 1/1 feitas ✓\nTudo feito hoje!\nAmanhã ainda está vazio."
        );
    }

    #[test]
    fn levar_todas_ignora_concluidas_e_usa_amanha() {
        let s = summarize(&board(), day(10));
        assert_eq!(
            move_all_commands(&s, day(11)),
            [
                json!({ "type": "move_task", "taskId": "b", "date": "2026-12-11" }),
                json!({ "type": "move_task", "taskId": "c", "date": "2026-12-11" }),
            ]
        );
    }

    #[test]
    fn envia_no_horario_e_nao_antes() {
        assert!(!should_send_ritual(
            at(10, 20, 59),
            &on("21:00"),
            None,
            true
        ));
        assert!(should_send_ritual(at(10, 21, 0), &on("21:00"), None, true));
    }

    #[test]
    fn recupera_quando_o_app_abre_depois_do_horario() {
        assert!(should_send_ritual(
            at(10, 22, 30),
            &on("21:00"),
            Some(day(9)),
            true
        ));
        assert!(should_send_ritual(
            at(10, 23, 59),
            &on("21:00"),
            Some(day(9)),
            true
        ));
    }

    #[test]
    fn nunca_envia_duas_vezes_no_mesmo_dia() {
        assert!(!should_send_ritual(
            at(10, 22, 0),
            &on("21:00"),
            Some(day(10)),
            true
        ));
    }

    #[test]
    fn virada_de_dia_libera_novo_envio_so_no_horario() {
        assert!(!should_send_ritual(
            at(11, 0, 5),
            &on("21:00"),
            Some(day(10)),
            true
        ));
        assert!(should_send_ritual(
            at(11, 21, 0),
            &on("21:00"),
            Some(day(10)),
            true
        ));
    }

    #[test]
    fn horario_configurado_diferente() {
        assert!(should_send_ritual(at(10, 7, 0), &on("07:00"), None, true));
        assert!(!should_send_ritual(at(10, 6, 59), &on("07:00"), None, true));
    }

    #[test]
    fn nao_envia_desligado_ou_sem_bot() {
        let off = RitualSettings {
            enabled: false,
            ..on("21:00")
        };
        assert!(!should_send_ritual(at(10, 21, 30), &off, None, true));
        assert!(!should_send_ritual(
            at(10, 21, 30),
            &on("21:00"),
            None,
            false
        ));
    }

    #[test]
    fn proximo_despertar_respeita_horario_e_teto() {
        assert_eq!(
            next_wake(at(10, 20, 55), &on("21:00")),
            Duration::from_secs(5 * 60)
        );
        assert_eq!(next_wake(at(10, 12, 0), &on("21:00")), MAX_WAKE);
        assert_eq!(next_wake(at(10, 21, 30), &on("21:00")), MAX_WAKE);
    }

    #[test]
    fn sem_ia_a_mensagem_explica_o_que_funciona() {
        let s = summarize(&board(), day(10));
        let (with_ai, buttons) = compose(&s, true);
        assert!(buttons);
        assert_eq!(with_ai, format_ritual(&s));
        let (without_ai, _) = compose(&s, false);
        assert!(without_ai.ends_with("Use os botões ou mande \"amanhã: tarefa\" para planejar."));

        let (empty, buttons) = compose(&summarize(&[], day(10)), false);
        assert!(!buttons);
        assert!(empty.ends_with("Mande \"amanhã: tarefa\" para planejar."));
    }

    #[test]
    fn botoes_carregam_acao_e_data() {
        let kb = keyboard(day(10));
        assert_eq!(
            kb["inline_keyboard"][0][0]["callback_data"],
            "ritual:move:2026-12-10"
        );
        assert_eq!(
            parse_callback("ritual:keep:2026-12-10"),
            Some((Action::Keep, day(10)))
        );
        assert_eq!(parse_callback("ritual:move:ontem"), None);
        assert_eq!(parse_callback("outra:move:2026-12-10"), None);
    }

    #[test]
    fn resposta_depois_de_levar() {
        let s = summarize(&board(), day(10));
        let one = json!({ "applied": [{ "type": "move_task", "taskId": "c" }], "rejected": [] });
        assert_eq!(
            after_move_reply(&s, &one),
            "Levei \"tarefa c\" para amanhã.\nAmanhã: tarefa d · tarefa c."
        );
        let both = json!({
            "applied": [{ "taskId": "b" }],
            "rejected": [{ "cmd": { "taskId": "c" }, "reason": "tarefa já está nesse dia" }]
        });
        assert_eq!(
            after_move_reply(&s, &both),
            "Levei \"tarefa b\" para amanhã.\n✗ tarefa c — tarefa já está nesse dia\nAmanhã: tarefa d · tarefa b."
        );
        assert_eq!(
            after_move_reply(&s, &json!({})),
            "Nada pendente para levar."
        );
    }

    #[test]
    fn historico_guarda_referencia_de_ids_que_o_usuario_nao_ve() {
        let s = summarize(&board(), day(10));
        let (sent, _) = compose(&s, true);
        let stored = history_text(&sent, &s);
        assert!(!sent.contains("referência"));
        assert!(stored.starts_with(&sent));
        assert!(stored.ends_with("\n[referência: 1 → id b; 2 → id c]"));
        let empty = summarize(&[], day(10));
        assert_eq!(history_text("Dia livre", &empty), "Dia livre");
    }

    fn week_board() -> Vec<Value> {
        let mut noted = task("n", "2026-12-12", "done", 1.0);
        noted["note"] = json!({ "text": "ligar\n antes   das 10h" });
        let mut delayed = task("ed", "2026-12-13", "todo", 1.0);
        delayed["postponed"] = json!(3);
        delayed["subtasks"] =
            json!([{ "text": "ler cap 1", "done": true }, { "text": "exercícios", "done": false }]);
        let mut other = task("mail", "2026-12-14", "todo", 1.0);
        other["postponed"] = json!(1);
        vec![
            task("a", "2026-12-07", "done", 1.0),
            task("b", "2026-12-07", "todo", 2.0),
            noted,
            delayed,
            other,
            task("antiga", "2026-12-06", "done", 1.0),
        ]
    }

    #[test]
    fn resumo_semanal_deterministico() {
        assert_eq!(
            weekly_summary(&week_board(), day(13)),
            "Resumo da semana (07/12 a 13/12)\nseg 07/12: 1/2\nter 08/12: sem tarefas\nqua 09/12: sem tarefas\nqui 10/12: sem tarefas\nsex 11/12: sem tarefas\nsáb 12/12: 1/1\ndom 13/12: 0/1\nTotal: 2/4 feitas\nMais adiadas: tarefa ed (3x), tarefa mail (1x)"
        );
    }

    #[test]
    fn material_para_ia_tem_passos_notas_e_adiamentos() {
        let m = weekly_material(&week_board(), day(13));
        assert!(m.contains("- [feita] tarefa n | nota: ligar antes das 10h"));
        assert!(
            m.contains("- [não feita] tarefa ed | passos: ler cap 1 ✓, exercícios ✗ | adiada 3x")
        );
        assert!(!m.contains("antiga"));
        assert_eq!(
            weekly_material(&[], day(13)),
            "Nenhuma tarefa nos últimos 7 dias."
        );
    }

    #[test]
    fn resumo_semanal_so_aos_domingos_com_ritual_e_toggle_ligados() {
        let off = RitualSettings {
            enabled: false,
            ..on("21:00")
        };
        assert!(weekly_due(day(13), &on("21:00"), true));
        assert!(!weekly_due(day(12), &on("21:00"), true));
        assert!(!weekly_due(day(13), &on("21:00"), false));
        assert!(!weekly_due(day(13), &off, true));
    }

    const FAKE_USAGE: Usage = Usage {
        prompt_tokens: 80,
        completion_tokens: 8,
        cost: Some(0.5),
    };

    struct FakeModel(Result<&'static str, crate::llm::LlmError>);

    impl ChatModel for FakeModel {
        async fn chat(
            &self,
            messages: &[ChatMessage],
            tools: &Value,
        ) -> Result<crate::llm::ChatResponse, crate::llm::LlmError> {
            assert_eq!(messages[0].role, "system");
            assert_eq!(tools, &json!([]));
            self.0.clone().map(|text| crate::llm::ChatResponse {
                message: ChatMessage::assistant(text),
                usage: Some(FAKE_USAGE),
            })
        }
    }

    #[test]
    fn resumo_com_ia_e_fallback_deterministico() {
        let tasks = week_board();
        let block = tauri::async_runtime::block_on;
        assert_eq!(
            block(weekly_message(
                Some(&FakeModel(Ok("  Semana boa.  "))),
                &tasks,
                day(13)
            )),
            Weekly {
                text: "Resumo da semana\nSemana boa.".into(),
                source: "ai",
                error_kind: None,
                usage: Some(FAKE_USAGE),
            }
        );
        let fallback = |error_kind, usage| Weekly {
            text: weekly_summary(&tasks, day(13)),
            source: "deterministic",
            error_kind,
            usage,
        };
        assert_eq!(
            block(weekly_message(
                Some(&FakeModel(Err(crate::llm::LlmError::Timeout))),
                &tasks,
                day(13)
            )),
            fallback(Some("timeout"), None)
        );
        assert_eq!(
            block(weekly_message(Some(&FakeModel(Ok("   "))), &tasks, day(13))),
            fallback(Some("empty"), Some(FAKE_USAGE))
        );
        assert_eq!(
            block(weekly_message::<FakeModel>(None, &tasks, day(13))),
            fallback(None, None)
        );
    }

    #[test]
    fn status_do_envio_agendado() {
        let t = parse_time("21:00").unwrap();
        assert_eq!(scheduled_status(at(10, 21, 0), t), "sent");
        assert_eq!(scheduled_status(at(10, 21, 5), t), "sent");
        assert_eq!(scheduled_status(at(10, 21, 6), t), "recovered");
        assert_eq!(scheduled_status(at(10, 23, 30), t), "recovered");
    }

    #[test]
    fn conta_tarefas_movidas_pelo_botao() {
        let result = json!({
            "applied": [{ "taskId": "a" }, { "taskId": "b" }],
            "rejected": [{ "cmd": { "taskId": "c" }, "reason": "x" }]
        });
        assert_eq!(moved_count(&result), 2);
        assert_eq!(moved_count(&json!({})), 0);
    }

    #[test]
    fn log_do_ritual_nao_tem_texto_de_tarefa() {
        let entries = [
            serde_json::to_value(RitualLog {
                ts: 1,
                kind: "ritual",
                status: "skipped",
                reason: Some("send_failed"),
            })
            .unwrap(),
            serde_json::to_value(ButtonLog {
                ts: 1,
                kind: "button",
                action: "move",
                moved: 2,
            })
            .unwrap(),
            serde_json::to_value(WeeklyLog {
                ts: 1,
                kind: "weekly",
                source: "deterministic",
                error_kind: Some("timeout"),
                provider: Some("openrouter"),
                model: Some("m".into()),
                tokens_in: 1,
                tokens_out: 1,
                cost: None,
            })
            .unwrap(),
        ];
        let keys: Vec<Vec<String>> = entries
            .iter()
            .map(|e| e.as_object().unwrap().keys().cloned().collect())
            .collect();
        assert_eq!(keys[0], ["kind", "reason", "status", "ts"]);
        assert_eq!(keys[1], ["action", "kind", "moved", "ts"]);
        assert_eq!(
            keys[2],
            [
                "cost",
                "error_kind",
                "kind",
                "model",
                "provider",
                "source",
                "tokens_in",
                "tokens_out",
                "ts"
            ]
        );
    }

    #[test]
    fn horario_invalido_nao_e_aceito() {
        assert_eq!(parse_time("25:00"), None);
        assert_eq!(parse_time(" 07:30 "), NaiveTime::from_hms_opt(7, 30, 0));
        assert_eq!(default_time(), NaiveTime::from_hms_opt(21, 0, 0).unwrap());
    }
}
