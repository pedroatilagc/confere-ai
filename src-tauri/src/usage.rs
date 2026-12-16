use chrono::{DateTime, Days, TimeZone};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Runtime};

use crate::agent_loop;

const WINDOW_DAYS: u64 = 7;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelUsage {
    pub provider: String,
    pub model: String,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub cost: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Period {
    pub models: Vec<ModelUsage>,
    pub audio_seconds: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct UsageSummary {
    pub today: Period,
    pub week: Period,
}

impl Period {
    fn add(&mut self, entry: &Value) {
        if entry["kind"] == "audio" {
            if entry["result"] == "ok" {
                self.audio_seconds += entry["duration_s"].as_u64().unwrap_or(0);
            }
            return;
        }
        let Some(call) = model_call(entry) else {
            return;
        };
        match self
            .models
            .iter_mut()
            .find(|m| m.provider == call.provider && m.model == call.model)
        {
            Some(m) => {
                m.tokens_in += call.tokens_in;
                m.tokens_out += call.tokens_out;
                m.cost = m.cost.zip(call.cost).map(|(a, b)| a + b);
            }
            None => self.models.push(call),
        }
    }

    fn sort(&mut self) {
        self.models.sort_by(|a, b| {
            (b.tokens_in + b.tokens_out)
                .cmp(&(a.tokens_in + a.tokens_out))
                .then_with(|| a.model.cmp(&b.model))
        });
    }
}

fn model_call(entry: &Value) -> Option<ModelUsage> {
    let provider = entry["provider"].as_str()?.to_string();
    let model = entry["model"].as_str()?.to_string();
    let tokens_in = entry["tokens_in"].as_u64().unwrap_or(0);
    let tokens_out = entry["tokens_out"].as_u64().unwrap_or(0);
    if tokens_in + tokens_out == 0 && entry["error_kind"].is_string() {
        return None;
    }
    let cost = if provider == "ollama" {
        Some(0.0)
    } else {
        entry["cost"].as_f64()
    };
    Some(ModelUsage {
        provider,
        model,
        tokens_in,
        tokens_out,
        cost,
    })
}

pub fn summarize<Tz: TimeZone>(log: &str, now: &DateTime<Tz>) -> UsageSummary {
    let today = now.date_naive();
    let first = today - Days::new(WINDOW_DAYS - 1);
    let mut summary = UsageSummary::default();
    for entry in log
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
    {
        let Some(day) = entry["ts"]
            .as_i64()
            .and_then(|ts| now.timezone().timestamp_millis_opt(ts).single())
            .map(|t| t.date_naive())
        else {
            continue;
        };
        if day < first || day > today {
            continue;
        }
        summary.week.add(&entry);
        if day == today {
            summary.today.add(&entry);
        }
    }
    summary.today.sort();
    summary.week.sort();
    summary
}

#[tauri::command]
pub fn usage_summary<R: Runtime>(app: AppHandle<R>) -> UsageSummary {
    summarize(&agent_loop::read_log(&app), &chrono::Local::now())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;
    use serde_json::json;

    fn at(day: u32, hour: u32) -> DateTime<FixedOffset> {
        FixedOffset::west_opt(3 * 3600)
            .unwrap()
            .with_ymd_and_hms(2026, 12, day, hour, 0, 0)
            .unwrap()
    }

    fn call(day: u32, hour: u32, model: &str, tokens: (u64, u64), cost: Value) -> Value {
        json!({
            "ts": at(day, hour).timestamp_millis(),
            "provider": "openrouter",
            "model": model,
            "tokens_in": tokens.0,
            "tokens_out": tokens.1,
            "cost": cost,
            "error_kind": null
        })
    }

    fn summary(entries: &[Value]) -> UsageSummary {
        let log: Vec<String> = entries.iter().map(Value::to_string).collect();
        summarize(&log.join("\n"), &at(14, 22))
    }

    fn usage(model: &str, tokens: (u64, u64), cost: Option<f64>) -> ModelUsage {
        ModelUsage {
            provider: "openrouter".into(),
            model: model.into(),
            tokens_in: tokens.0,
            tokens_out: tokens.1,
            cost,
        }
    }

    #[test]
    fn soma_por_modelo_hoje_e_na_semana() {
        let s = summary(&[
            call(10, 9, "a", (1000, 100), json!(0.5)),
            call(14, 9, "a", (100, 10), json!(0.25)),
            call(14, 10, "b", (300, 30), json!(0.125)),
            call(14, 11, "a", (100, 10), json!(0.25)),
        ]);
        assert_eq!(
            s.today.models,
            [
                usage("b", (300, 30), Some(0.125)),
                usage("a", (200, 20), Some(0.5))
            ]
        );
        assert_eq!(
            s.week.models,
            [
                usage("a", (1200, 120), Some(1.0)),
                usage("b", (300, 30), Some(0.125))
            ]
        );
    }

    #[test]
    fn custo_ausente_deixa_o_total_do_modelo_sem_custo() {
        let mut old = call(14, 9, "a", (100, 10), Value::Null);
        old.as_object_mut().unwrap().remove("cost");
        let s = summary(&[
            old,
            call(14, 10, "a", (100, 10), json!(0.25)),
            call(14, 11, "b", (50, 5), json!(0.0)),
        ]);
        assert_eq!(
            s.today.models,
            [usage("a", (200, 20), None), usage("b", (50, 5), Some(0.0))]
        );
    }

    #[test]
    fn chamada_sem_usage_aparece_sem_numeros() {
        let s = summary(&[call(14, 9, "a", (0, 0), Value::Null)]);
        assert_eq!(s.today.models, [usage("a", (0, 0), None)]);
    }

    #[test]
    fn chamada_que_falhou_nao_conta() {
        let mut failed = call(14, 9, "a", (0, 0), Value::Null);
        failed["error_kind"] = json!("timeout");
        let s = summary(&[failed, call(14, 10, "a", (10, 1), json!(0.5))]);
        assert_eq!(s.today.models, [usage("a", (10, 1), Some(0.5))]);
    }

    #[test]
    fn ollama_custa_zero_mesmo_em_log_antigo() {
        let mut local = call(14, 9, "qwen3:8b", (10, 1), Value::Null);
        local["provider"] = json!("ollama");
        assert_eq!(summary(&[local]).today.models[0].cost, Some(0.0));
    }

    #[test]
    fn audio_soma_so_o_que_foi_transcrito() {
        let audio = |day, seconds, result: &str| {
            json!({
                "ts": at(day, 9).timestamp_millis(), "kind": "audio", "provider": "groq",
                "model": "whisper", "duration_s": seconds, "result": result
            })
        };
        let s = summary(&[audio(12, 20, "ok"), audio(14, 7, "ok"), audio(14, 60, "x")]);
        assert_eq!((s.today.audio_seconds, s.week.audio_seconds), (7, 27));
        assert!(s.week.models.is_empty());
    }

    #[test]
    fn respeita_a_janela_no_fuso_local() {
        let s = summary(&[
            call(7, 23, "fora", (1, 1), json!(0.0)),
            call(8, 0, "primeiro", (2, 2), json!(0.0)),
            call(13, 23, "ontem", (1, 1), json!(0.0)),
            call(15, 0, "futuro", (1, 1), json!(0.0)),
        ]);
        let names: Vec<&str> = s.week.models.iter().map(|m| m.model.as_str()).collect();
        assert_eq!(names, ["primeiro", "ontem"]);
        assert!(s.today.models.is_empty());
    }

    #[test]
    fn ignora_linhas_invalidas_e_outros_eventos() {
        let ritual = json!({ "ts": at(14, 9).timestamp_millis(), "kind": "ritual" });
        let log = format!("{{quebrada\n\n{ritual}\n{{}}");
        assert_eq!(summarize(&log, &at(14, 22)), UsageSummary::default());
        assert_eq!(summarize("", &at(14, 22)), UsageSummary::default());
    }
}
