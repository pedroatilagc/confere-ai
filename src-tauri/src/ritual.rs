use std::collections::HashSet;
use std::sync::Mutex;
use std::time::Duration;

use chrono::{Days, NaiveDate, NaiveDateTime, NaiveTime};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, Runtime};
use tokio::sync::Notify;

use crate::conversation::Conversations;
use crate::llm::ChatMessage;
use crate::{secrets, telegram};

pub const DEFAULT_TIME: &str = "21:00";
const MAX_WAKE: Duration = Duration::from_secs(15 * 60);
const PENDING_WINDOW_DAYS: u64 = 6;
const HINT_WITH_BUTTONS: &str = "Use os botões ou mande \"amanhã: tarefa\" para planejar.";
const HINT_PLAN: &str = "Mande \"amanhã: tarefa\" para planejar.";
const CALLBACK_PREFIX: &str = "ritual";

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
) -> bool {
    let summary = summarize(&telegram::all_tasks(app), today);
    let (text, buttons) = compose(&summary, telegram::ai_enabled(app));
    let sent = telegram::send_with(http, token, chat, &text, buttons.then(|| keyboard(today)))
        .await
        .is_some();
    if sent {
        remember(app, chat, history_text(&text, &summary));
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
            if should_send_ritual(now, &config, last_sent(&app), ready)
                && let (Some(token), Some(chat)) = (secrets::bot_token(), chat_id(&app))
                && send_ritual(&app, &http, &token, &chat, now.date()).await
            {
                telegram::set_config_value(&app, "ritualLastSent", json!(key(now.date())));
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
            "Esse ritual já passou. Mande /ritual para ver o de hoje.".to_string()
        }
        Some((Action::Keep, _)) => "Combinado, até amanhã.".to_string(),
        Some((Action::Move, _)) => {
            let summary = summarize(&telegram::all_tasks(app), today);
            let cmds = move_all_commands(&summary, today + Days::new(1));
            if cmds.is_empty() {
                "Nada pendente para levar.".to_string()
            } else {
                match telegram::dispatch(app, cmds).await {
                    Some(result) => after_move_reply(&summary, &result),
                    None => "Não consegui falar com o app. A janela está aberta?".to_string(),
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
    if send_ritual(&app, &http_client(), &token, &chat, today).await {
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

    #[test]
    fn horario_invalido_nao_e_aceito() {
        assert_eq!(parse_time("25:00"), None);
        assert_eq!(parse_time(" 07:30 "), NaiveTime::from_hms_opt(7, 30, 0));
        assert_eq!(default_time(), NaiveTime::from_hms_opt(21, 0, 0).unwrap());
    }
}
