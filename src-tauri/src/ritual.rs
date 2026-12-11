use std::time::Duration;

use chrono::{Days, NaiveDate, NaiveDateTime, NaiveTime};
use serde_json::{Value, json};

pub const DEFAULT_TIME: &str = "21:00";
const MAX_WAKE: Duration = Duration::from_secs(15 * 60);
const PENDING_WINDOW_DAYS: u64 = 6;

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
    fn horario_invalido_nao_e_aceito() {
        assert_eq!(parse_time("25:00"), None);
        assert_eq!(parse_time(" 07:30 "), NaiveTime::from_hms_opt(7, 30, 0));
        assert_eq!(default_time(), NaiveTime::from_hms_opt(21, 0, 0).unwrap());
    }
}
