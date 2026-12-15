use std::fmt;
use std::future::Future;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Runtime};

use crate::{agent, agent_loop, secrets, telegram};

const TIMEOUT: Duration = Duration::from_secs(30);
const MAX_ATTEMPTS: u32 = 3;
const TEMPERATURE: f64 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Openrouter,
    Ollama,
}

impl Provider {
    pub fn default_base_url(self) -> &'static str {
        match self {
            Provider::Openrouter => "https://openrouter.ai/api/v1",
            Provider::Ollama => "http://localhost:11434/v1",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Provider::Openrouter => "openrouter",
            Provider::Ollama => "ollama",
        }
    }
}

#[derive(Clone)]
pub struct ModelConfig {
    pub provider: Provider,
    pub base_url: String,
    pub model: String,
    api_key: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

impl ChatMessage {
    pub fn system(text: impl Into<String>) -> Self {
        Self::text("system", text)
    }

    pub fn user(text: impl Into<String>) -> Self {
        Self::text("user", text)
    }

    pub fn assistant(text: impl Into<String>) -> Self {
        Self::text("assistant", text)
    }

    pub fn tool(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            tool_call_id: Some(id.into()),
            ..Self::text("tool", text)
        }
    }

    fn text(role: &str, text: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: Some(text.into()),
            tool_calls: None,
            tool_call_id: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    #[serde(rename = "type", default = "function_kind")]
    pub kind: String,
    pub function: FunctionCall,
}

fn function_kind() -> String {
    "function".into()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FunctionCall {
    pub name: String,
    #[serde(default)]
    pub arguments: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
pub struct Usage {
    #[serde(default)]
    pub prompt_tokens: u64,
    #[serde(default)]
    pub completion_tokens: u64,
    #[serde(default)]
    pub cost: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChatResponse {
    pub message: ChatMessage,
    pub usage: Option<Usage>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LlmError {
    NotConfigured(&'static str),
    Network,
    Timeout,
    Auth,
    RateLimit,
    BadResponse(String),
}

impl LlmError {
    pub fn kind(&self) -> &'static str {
        match self {
            LlmError::NotConfigured(_) => "not_configured",
            LlmError::Network => "network",
            LlmError::Timeout => "timeout",
            LlmError::Auth => "auth",
            LlmError::RateLimit => "rate_limit",
            LlmError::BadResponse(_) => "bad_response",
        }
    }
}

impl fmt::Display for LlmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LlmError::NotConfigured(what) => write!(f, "{what}"),
            LlmError::Network => write!(f, "sem conexão com o provedor"),
            LlmError::Timeout => write!(f, "o provedor demorou demais para responder"),
            LlmError::Auth => write!(f, "chave da API inválida ou sem permissão"),
            LlmError::RateLimit => write!(f, "limite de uso do provedor atingido"),
            LlmError::BadResponse(why) => write!(f, "resposta inválida do provedor: {why}"),
        }
    }
}

pub trait ChatModel {
    fn chat(
        &self,
        messages: &[ChatMessage],
        tools: &Value,
    ) -> impl Future<Output = Result<ChatResponse, LlmError>> + Send;
}

pub struct HttpModel {
    http: reqwest::Client,
    config: ModelConfig,
}

impl HttpModel {
    pub fn new(config: ModelConfig) -> Self {
        let http = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .build()
            .expect("cliente http");
        Self { http, config }
    }

    pub fn config(&self) -> &ModelConfig {
        &self.config
    }
}

impl ChatModel for HttpModel {
    async fn chat(
        &self,
        messages: &[ChatMessage],
        tools: &Value,
    ) -> Result<ChatResponse, LlmError> {
        let url = format!(
            "{}/chat/completions",
            self.config.base_url.trim_end_matches('/')
        );
        let body = request_body(&self.config.model, messages, tools);
        let mut attempt = 0;
        loop {
            let mut req = self.http.post(&url).json(&body);
            if let Some(key) = &self.config.api_key {
                req = req.bearer_auth(key);
            }
            let resp = req.send().await.map_err(from_reqwest)?;
            let status = resp.status().as_u16();
            if (200..300).contains(&status) {
                let value: Value = resp
                    .json()
                    .await
                    .map_err(|_| LlmError::BadResponse("JSON ilegível".into()))?;
                let mut parsed = parse_response(&value)?;
                parsed.usage = priced(self.config.provider, parsed.usage);
                return Ok(parsed);
            }
            let retry_after = resp
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .map(String::from);
            attempt += 1;
            match retry_delay(status, attempt, retry_after.as_deref()) {
                Some(delay) => tokio::time::sleep(delay).await,
                None => {
                    let detail = resp.text().await.unwrap_or_default();
                    return Err(status_error(status, &detail));
                }
            }
        }
    }
}

fn request_body(model: &str, messages: &[ChatMessage], tools: &Value) -> Value {
    let mut body = json!({
        "model": model,
        "messages": messages,
        "temperature": TEMPERATURE,
    });
    if tools.as_array().is_some_and(|t| !t.is_empty()) {
        body["tools"] = tools.clone();
    }
    body
}

pub(crate) fn from_reqwest(e: reqwest::Error) -> LlmError {
    if e.is_timeout() {
        LlmError::Timeout
    } else {
        LlmError::Network
    }
}

pub(crate) fn retry_delay(
    status: u16,
    attempt: u32,
    retry_after: Option<&str>,
) -> Option<Duration> {
    let retryable = status == 429 || (500..600).contains(&status);
    if !retryable || attempt >= MAX_ATTEMPTS {
        return None;
    }
    let backoff = Duration::from_secs(1 << (attempt - 1));
    let asked = retry_after
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(|s| Duration::from_secs(s.min(10)));
    Some(asked.unwrap_or(backoff))
}

pub(crate) fn status_error(status: u16, detail: &str) -> LlmError {
    match status {
        401 | 403 => LlmError::Auth,
        429 => LlmError::RateLimit,
        _ => {
            let message = serde_json::from_str::<Value>(detail)
                .ok()
                .and_then(|v| v["error"]["message"].as_str().map(String::from))
                .unwrap_or_default();
            let message: String = message.chars().take(160).collect();
            LlmError::BadResponse(format!("HTTP {status} {message}").trim().to_string())
        }
    }
}

fn parse_response(value: &Value) -> Result<ChatResponse, LlmError> {
    let message = value["choices"][0]["message"].clone();
    if message.is_null() {
        return Err(LlmError::BadResponse("sem choices[0].message".into()));
    }
    let message: ChatMessage = serde_json::from_value(message)
        .map_err(|_| LlmError::BadResponse("mensagem fora do formato".into()))?;
    let usage = serde_json::from_value(value["usage"].clone()).ok();
    Ok(ChatResponse { message, usage })
}

fn priced(provider: Provider, usage: Option<Usage>) -> Option<Usage> {
    match provider {
        Provider::Openrouter => usage,
        Provider::Ollama => Some(Usage {
            cost: Some(0.0),
            ..usage.unwrap_or_default()
        }),
    }
}

pub fn model_config<R: Runtime>(app: &AppHandle<R>) -> Result<ModelConfig, LlmError> {
    let provider = telegram::config_value(app, "aiProvider")
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or(Provider::Openrouter);
    let model = telegram::config_value(app, "aiModel")
        .and_then(|v| v.as_str().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .ok_or(LlmError::NotConfigured("nenhum modelo escolhido"))?;
    let base_url = telegram::config_value(app, "aiBaseUrl")
        .and_then(|v| v.as_str().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| provider.default_base_url().to_string());
    let api_key = match provider {
        Provider::Openrouter => Some(secrets::openrouter_key().ok_or(LlmError::NotConfigured(
            "chave do OpenRouter não configurada",
        ))?),
        Provider::Ollama => None,
    };
    Ok(ModelConfig {
        provider,
        base_url,
        model,
        api_key,
    })
}

pub fn tools() -> Value {
    serde_json::from_str(agent::TOOLS_JSON).unwrap_or_else(|_| json!([]))
}

#[derive(Serialize)]
pub struct ModelInfo {
    id: String,
    name: String,
}

#[tauri::command]
pub async fn llm_models() -> Result<Vec<ModelInfo>, String> {
    let http = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(|e| e.to_string())?;
    let url = format!(
        "{}/models?supported_parameters=tools",
        Provider::Openrouter.default_base_url()
    );
    let value: Value = http
        .get(url)
        .send()
        .await
        .map_err(|e| from_reqwest(e).to_string())?
        .json()
        .await
        .map_err(|_| LlmError::BadResponse("JSON ilegível".into()).to_string())?;
    Ok(tool_models(&value))
}

fn tool_models(value: &Value) -> Vec<ModelInfo> {
    let mut models: Vec<ModelInfo> = value["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| {
            m["supported_parameters"]
                .as_array()
                .is_some_and(|p| p.iter().any(|x| x == "tools"))
        })
        .filter_map(|m| {
            let id = m["id"].as_str()?.to_string();
            let name = m["name"].as_str().unwrap_or(&id).to_string();
            Some(ModelInfo { id, name })
        })
        .collect();
    models.sort_by_key(|m| m.name.to_lowercase());
    models
}

#[derive(Debug, Serialize)]
struct TestLog<'a> {
    ts: i64,
    kind: &'static str,
    provider: &'static str,
    model: &'a str,
    tokens_in: u64,
    tokens_out: u64,
    cost: Option<f64>,
}

#[tauri::command]
pub async fn llm_test<R: Runtime>(app: AppHandle<R>, message: String) -> Result<Value, String> {
    let model = HttpModel::new(model_config(&app).map_err(|e| e.to_string())?);
    let today = chrono::Local::now().date_naive();
    let messages = [
        ChatMessage::system(agent::system_prompt(today)),
        ChatMessage::user(message),
    ];
    let resp = model
        .chat(&messages, &tools())
        .await
        .map_err(|e| e.to_string())?;
    let usage = resp.usage.unwrap_or_default();
    let ts = chrono::Utc::now().timestamp_millis();
    agent_loop::log_event(
        &app,
        ts,
        &TestLog {
            ts,
            kind: "test",
            provider: model.config().provider.name(),
            model: &model.config().model,
            tokens_in: usage.prompt_tokens,
            tokens_out: usage.completion_tokens,
            cost: usage.cost,
        },
    );
    let calls: Vec<Value> = resp
        .message
        .tool_calls
        .unwrap_or_default()
        .into_iter()
        .map(|c| json!({ "name": c.function.name, "arguments": c.function.arguments }))
        .collect();
    Ok(json!({
        "provider": model.config().provider.name(),
        "model": model.config().model,
        "toolCalls": calls,
        "text": resp.message.content.unwrap_or_default(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_so_em_429_e_5xx_com_backoff() {
        assert_eq!(retry_delay(429, 1, None), Some(Duration::from_secs(1)));
        assert_eq!(retry_delay(503, 2, None), Some(Duration::from_secs(2)));
        assert_eq!(retry_delay(500, 3, None), None);
        assert_eq!(retry_delay(400, 1, None), None);
        assert_eq!(retry_delay(401, 1, None), None);
    }

    #[test]
    fn retry_respeita_retry_after_com_teto() {
        assert_eq!(retry_delay(429, 1, Some("3")), Some(Duration::from_secs(3)));
        assert_eq!(
            retry_delay(429, 1, Some("120")),
            Some(Duration::from_secs(10))
        );
    }

    #[test]
    fn status_vira_erro_classificado() {
        assert_eq!(status_error(401, ""), LlmError::Auth);
        assert_eq!(status_error(429, ""), LlmError::RateLimit);
        assert_eq!(
            status_error(400, r#"{"error":{"message":"modelo não existe"}}"#),
            LlmError::BadResponse("HTTP 400 modelo não existe".into())
        );
    }

    #[test]
    fn le_resposta_com_tool_calls_e_usage() {
        let value = json!({
            "choices": [{ "message": {
                "role": "assistant",
                "content": null,
                "tool_calls": [{ "id": "c1", "type": "function",
                    "function": { "name": "add_task", "arguments": "{\"text\":\"pão\",\"day\":\"today\"}" } }]
            }}],
            "usage": { "prompt_tokens": 100, "completion_tokens": 12, "cost": 0.00014 }
        });
        let resp = parse_response(&value).unwrap();
        let calls = resp.message.tool_calls.unwrap();
        assert_eq!(calls[0].function.name, "add_task");
        assert_eq!(
            resp.usage,
            Some(Usage {
                prompt_tokens: 100,
                completion_tokens: 12,
                cost: Some(0.00014)
            })
        );
    }

    #[test]
    fn custo_ausente_ou_nulo_nao_perde_os_tokens() {
        for usage in [
            json!({ "prompt_tokens": 5, "completion_tokens": 2 }),
            json!({ "prompt_tokens": 5, "completion_tokens": 2, "cost": null }),
        ] {
            let value = json!({
                "choices": [{ "message": { "role": "assistant", "content": "oi" } }],
                "usage": usage
            });
            let usage = parse_response(&value).unwrap().usage.unwrap();
            assert_eq!((usage.prompt_tokens, usage.cost), (5, None));
        }
    }

    #[test]
    fn ollama_tem_custo_zero_e_openrouter_so_o_informado() {
        let usage = Usage {
            prompt_tokens: 5,
            completion_tokens: 2,
            cost: None,
        };
        assert_eq!(
            priced(Provider::Ollama, Some(usage)).unwrap().cost,
            Some(0.0)
        );
        assert_eq!(priced(Provider::Ollama, None).unwrap().cost, Some(0.0));
        assert_eq!(
            priced(Provider::Openrouter, Some(usage)).unwrap().cost,
            None
        );
        assert_eq!(priced(Provider::Openrouter, None), None);
    }

    #[test]
    fn resposta_sem_choices_e_erro() {
        assert!(matches!(
            parse_response(&json!({ "error": "x" })),
            Err(LlmError::BadResponse(_))
        ));
    }

    #[test]
    fn lista_so_modelos_com_tools() {
        let value = json!({ "data": [
            { "id": "b/modelo", "name": "Beta", "supported_parameters": ["tools", "temperature"] },
            { "id": "a/sem-tools", "name": "Alfa", "supported_parameters": ["temperature"] },
            { "id": "c/modelo", "name": "Alfa 2", "supported_parameters": ["tool_choice", "tools"] }
        ]});
        let ids: Vec<String> = tool_models(&value).into_iter().map(|m| m.id).collect();
        assert_eq!(ids, ["c/modelo", "b/modelo"]);
    }

    #[test]
    fn corpo_sem_tools_omite_o_campo() {
        let msgs = [ChatMessage::user("oi")];
        assert!(request_body("m", &msgs, &json!([])).get("tools").is_none());
        assert_eq!(
            request_body("m", &msgs, &json!([{"a":1}]))["tools"],
            json!([{"a":1}])
        );
    }

    #[test]
    fn mensagem_de_tool_serializa_no_formato_openai() {
        let v = serde_json::to_value(ChatMessage::tool("c1", "✓ aplicada")).unwrap();
        assert_eq!(
            v,
            json!({ "role": "tool", "content": "✓ aplicada", "tool_call_id": "c1" })
        );
    }
}
