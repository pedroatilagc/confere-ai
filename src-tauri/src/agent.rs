pub const AGENT_EVENT: &str = "agent://commands";

#[cfg(debug_assertions)]
#[tauri::command]
pub fn debug_inject(app: tauri::AppHandle, cmds: serde_json::Value) -> Result<(), String> {
    use tauri::Emitter;
    app.emit(AGENT_EVENT, serde_json::json!({ "id": null, "cmds": cmds }))
        .map_err(|e| e.to_string())
}

pub const SYSTEM_PROMPT: &str = include_str!("../../agent/system_prompt.md");
pub const TOOLS_JSON: &str = include_str!("../../agent/tools.json");
pub const WEEKLY_SUMMARY_PROMPT: &str = include_str!("../../agent/weekly_summary_prompt.md");
pub const TOOL_NAMES: [&str; 6] = [
    "add_task",
    "add_subtask",
    "complete_task",
    "complete_subtask",
    "move_task",
    "list_tasks",
];

pub fn system_prompt(today: chrono::NaiveDate) -> String {
    use chrono::{Datelike, Weekday};
    let weekday = match today.weekday() {
        Weekday::Mon => "segunda-feira",
        Weekday::Tue => "terça-feira",
        Weekday::Wed => "quarta-feira",
        Weekday::Thu => "quinta-feira",
        Weekday::Fri => "sexta-feira",
        Weekday::Sat => "sábado",
        Weekday::Sun => "domingo",
    };
    SYSTEM_PROMPT
        .replace("{{today}}", &today.format("%Y-%m-%d").to_string())
        .replace("{{weekday}}", weekday)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn tools() -> Vec<Value> {
        serde_json::from_str(TOOLS_JSON).expect("tools.json precisa ser JSON válido")
    }

    #[test]
    fn tools_json_tem_exatamente_as_tools_suportadas() {
        let mut names: Vec<String> = tools()
            .iter()
            .map(|t| t["function"]["name"].as_str().unwrap_or("").to_string())
            .collect();
        names.sort();
        let mut expected: Vec<String> = TOOL_NAMES.iter().map(|s| s.to_string()).collect();
        expected.sort();
        assert_eq!(names, expected);
    }

    #[test]
    fn cada_tool_tem_schema_de_objeto_fechado() {
        for t in tools() {
            assert_eq!(t["type"], "function");
            let params = &t["function"]["parameters"];
            assert_eq!(params["type"], "object", "{}", t["function"]["name"]);
            assert_eq!(params["additionalProperties"], false);
            assert!(params["required"].is_array());
        }
    }

    #[test]
    fn limites_de_texto_batem_com_o_dominio() {
        let max = |name: &str| {
            tools()
                .into_iter()
                .find(|t| t["function"]["name"] == name)
                .map(|t| t["function"]["parameters"]["properties"]["text"]["maxLength"].clone())
        };
        assert_eq!(max("add_task"), Some(Value::from(280)));
        assert_eq!(max("add_subtask"), Some(Value::from(140)));
    }

    #[test]
    fn prompt_recebe_data_e_dia_da_semana() {
        let day = chrono::NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let prompt = system_prompt(day);
        assert!(prompt.contains("Hoje é terça-feira, 2026-12-08."));
        assert!(!prompt.contains("{{"));
    }

    #[test]
    fn prompt_tem_marcadores_de_data() {
        assert!(SYSTEM_PROMPT.contains("{{today}}"));
        assert!(SYSTEM_PROMPT.contains("{{weekday}}"));
    }
}
