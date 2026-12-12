use std::future::Future;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Runtime};

use crate::llm::{LlmError, from_reqwest, retry_delay, status_error};
use crate::{secrets, telegram};

const TIMEOUT: Duration = Duration::from_secs(30);
const LANGUAGE: &str = "pt";
const FILE_NAME: &str = "voice.ogg";
const MIME: &str = "audio/ogg";
const MIN_LETTERS: usize = 2;
const HALLUCINATIONS: [&str; 7] = [
    "obrigado",
    "obrigada",
    "obrigado por assistir",
    "tchau",
    "legendas pela comunidade amara org",
    "inscreva se no canal",
    "e ai",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SttProvider {
    Groq,
    Openai,
    Custom,
}

impl SttProvider {
    pub fn default_base_url(self) -> &'static str {
        match self {
            SttProvider::Groq => "https://api.groq.com/openai/v1",
            SttProvider::Openai => "https://api.openai.com/v1",
            SttProvider::Custom => "",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            SttProvider::Groq => "whisper-large-v3-turbo",
            SttProvider::Openai => "gpt-4o-mini-transcribe",
            SttProvider::Custom => "",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            SttProvider::Groq => "groq",
            SttProvider::Openai => "openai",
            SttProvider::Custom => "custom",
        }
    }
}

#[derive(Clone, Debug)]
pub struct SttConfig {
    pub provider: SttProvider,
    pub base_url: String,
    pub model: String,
    api_key: Option<String>,
}

fn non_empty(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn resolve_config(
    provider: SttProvider,
    model: Option<String>,
    base_url: Option<String>,
    api_key: Option<String>,
) -> Result<SttConfig, LlmError> {
    let model = non_empty(model)
        .or_else(|| non_empty(Some(provider.default_model().into())))
        .ok_or(LlmError::NotConfigured("nenhum modelo de transcrição"))?;
    let base_url = non_empty(base_url)
        .or_else(|| non_empty(Some(provider.default_base_url().into())))
        .ok_or(LlmError::NotConfigured("URL do provedor de transcrição"))?;
    let api_key = non_empty(api_key);
    if api_key.is_none() && provider != SttProvider::Custom {
        return Err(LlmError::NotConfigured(
            "chave do provedor de transcrição não configurada",
        ));
    }
    Ok(SttConfig {
        provider,
        base_url,
        model,
        api_key,
    })
}

fn config_str<R: Runtime>(app: &AppHandle<R>, key: &str) -> Option<String> {
    telegram::config_value(app, key).and_then(|v| v.as_str().map(String::from))
}

pub fn stt_config<R: Runtime>(app: &AppHandle<R>) -> Result<SttConfig, LlmError> {
    let provider = telegram::config_value(app, "sttProvider")
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or(SttProvider::Groq);
    resolve_config(
        provider,
        config_str(app, "sttModel"),
        config_str(app, "sttBaseUrl"),
        secrets::stt_key(),
    )
}

pub fn stt_ready<R: Runtime>(app: &AppHandle<R>) -> bool {
    telegram::config_value(app, "voiceEnabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
        && stt_config(app).is_ok()
}

pub trait Transcriber {
    fn transcribe(&self, audio: Vec<u8>) -> impl Future<Output = Result<String, LlmError>> + Send;
}

pub fn form_fields(model: &str) -> [(&'static str, String); 3] {
    [
        ("model", model.to_string()),
        ("language", LANGUAGE.to_string()),
        ("response_format", "json".to_string()),
    ]
}

pub fn parse_transcription(body: &str) -> Result<String, LlmError> {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["text"].as_str().map(String::from))
        .ok_or_else(|| LlmError::BadResponse("transcrição sem text".into()))
}

fn normalize(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn clean_transcript(text: &str) -> Option<String> {
    let text = text.trim();
    if text.chars().filter(|c| c.is_alphabetic()).count() < MIN_LETTERS {
        return None;
    }
    if HALLUCINATIONS.contains(&normalize(text).as_str()) {
        return None;
    }
    Some(text.to_string())
}

pub struct HttpTranscriber {
    http: reqwest::Client,
    config: SttConfig,
}

impl HttpTranscriber {
    pub fn new(config: SttConfig) -> Self {
        let http = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .build()
            .expect("cliente http");
        Self { http, config }
    }

    pub fn config(&self) -> &SttConfig {
        &self.config
    }

    fn form(&self, audio: &[u8]) -> Result<reqwest::multipart::Form, LlmError> {
        let part = reqwest::multipart::Part::bytes(audio.to_vec())
            .file_name(FILE_NAME)
            .mime_str(MIME)
            .map_err(|_| LlmError::BadResponse("formato de áudio".into()))?;
        let form = form_fields(&self.config.model)
            .into_iter()
            .fold(reqwest::multipart::Form::new(), |f, (k, v)| f.text(k, v));
        Ok(form.part("file", part))
    }
}

impl Transcriber for HttpTranscriber {
    async fn transcribe(&self, audio: Vec<u8>) -> Result<String, LlmError> {
        let url = format!(
            "{}/audio/transcriptions",
            self.config.base_url.trim_end_matches('/')
        );
        let mut attempt = 0;
        loop {
            let mut req = self.http.post(&url).multipart(self.form(&audio)?);
            if let Some(key) = &self.config.api_key {
                req = req.bearer_auth(key);
            }
            let resp = req.send().await.map_err(from_reqwest)?;
            let status = resp.status().as_u16();
            if (200..300).contains(&status) {
                let body = resp.text().await.map_err(from_reqwest)?;
                return parse_transcription(&body);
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

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeTranscriber(Result<&'static str, LlmError>);

    impl Transcriber for FakeTranscriber {
        async fn transcribe(&self, audio: Vec<u8>) -> Result<String, LlmError> {
            assert!(!audio.is_empty());
            self.0.clone().map(String::from)
        }
    }

    fn block<T>(f: impl Future<Output = T>) -> T {
        tauri::async_runtime::block_on(f)
    }

    #[test]
    fn resposta_normal() {
        assert_eq!(
            parse_transcription(r#"{"text":"comprar pão amanhã"}"#),
            Ok("comprar pão amanhã".into())
        );
        assert_eq!(
            block(FakeTranscriber(Ok("leva a primeira")).transcribe(vec![1])),
            Ok("leva a primeira".into())
        );
    }

    #[test]
    fn resposta_sem_text_e_erro() {
        assert!(matches!(
            parse_transcription(r#"{"error":"x"}"#),
            Err(LlmError::BadResponse(_))
        ));
        assert!(parse_transcription("não é json").is_err());
    }

    #[test]
    fn transcricao_vazia_ou_alucinada_vira_nao_entendi() {
        assert_eq!(clean_transcript(""), None);
        assert_eq!(clean_transcript("   "), None);
        assert_eq!(clean_transcript("..."), None);
        assert_eq!(clean_transcript(" Obrigado. "), None);
        assert_eq!(clean_transcript("Obrigado por assistir!"), None);
        assert_eq!(clean_transcript("Legendas pela comunidade Amara.org"), None);
        assert_eq!(clean_transcript("a"), None);
    }

    #[test]
    fn frase_curta_legitima_e_aceita() {
        assert_eq!(clean_transcript(" pão "), Some("pão".into()));
        assert_eq!(
            clean_transcript("Obrigado, pode levar a primeira."),
            Some("Obrigado, pode levar a primeira.".into())
        );
    }

    #[test]
    fn erros_http_viram_o_tipo_certo() {
        assert_eq!(status_error(401, ""), LlmError::Auth);
        assert_eq!(status_error(429, ""), LlmError::RateLimit);
        assert!(matches!(status_error(500, ""), LlmError::BadResponse(_)));
        assert_eq!(retry_delay(503, 1, None), Some(Duration::from_secs(1)));
        assert_eq!(retry_delay(400, 1, None), None);
    }

    #[test]
    fn timeout_do_provedor() {
        let err = block(FakeTranscriber(Err(LlmError::Timeout)).transcribe(vec![1])).unwrap_err();
        assert_eq!(err.kind(), "timeout");
    }

    #[test]
    fn campos_do_formulario_multipart() {
        assert_eq!(
            form_fields("whisper-large-v3-turbo"),
            [
                ("model", "whisper-large-v3-turbo".to_string()),
                ("language", "pt".to_string()),
                ("response_format", "json".to_string()),
            ]
        );
    }

    #[test]
    fn padroes_por_provedor() {
        let groq = resolve_config(SttProvider::Groq, None, None, Some("k".into())).unwrap();
        assert_eq!(groq.base_url, "https://api.groq.com/openai/v1");
        assert_eq!(groq.model, "whisper-large-v3-turbo");
        let openai = resolve_config(
            SttProvider::Openai,
            Some(" ".into()),
            None,
            Some("k".into()),
        )
        .unwrap();
        assert_eq!(openai.base_url, "https://api.openai.com/v1");
        assert_eq!(openai.model, "gpt-4o-mini-transcribe");
    }

    #[test]
    fn configuracao_incompleta_nao_fica_pronta() {
        assert!(matches!(
            resolve_config(SttProvider::Groq, None, None, None),
            Err(LlmError::NotConfigured(_))
        ));
        assert!(matches!(
            resolve_config(SttProvider::Custom, Some("w".into()), None, None),
            Err(LlmError::NotConfigured(_))
        ));
        let local = resolve_config(
            SttProvider::Custom,
            Some("whisper".into()),
            Some("http://localhost:8000/v1".into()),
            None,
        )
        .unwrap();
        assert_eq!(local.api_key, None);
    }
}
