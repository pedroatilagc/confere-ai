use std::future::Future;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::telegram;

pub const MAX_DOWNLOAD_BYTES: u64 = 20 * 1024 * 1024;
pub const DEFAULT_MAX_SECONDS: u64 = 60;
const FILE_API: &str = "https://api.telegram.org/file";
pub const NOT_CONFIGURED: &str =
    "Para entender áudios, ative a transcrição nas Configurações do ConfereAí.";
const TOO_BIG: &str = "Áudio grande demais para baixar (máx. 20 MB). Pode mandar por texto?";

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Clip {
    pub file_id: String,
    #[serde(default)]
    pub duration: u64,
    #[serde(default)]
    pub file_size: Option<u64>,
}

#[derive(Debug, PartialEq)]
pub enum Step {
    Ignore,
    NotConfigured,
    TooLong(u64),
    TooBig,
    Fetch,
}

pub fn voice_step(
    authorized: Option<&str>,
    chat: &str,
    clip: &Clip,
    stt_ready: bool,
    max_secs: u64,
) -> Step {
    if authorized != Some(chat) {
        return Step::Ignore;
    }
    if !stt_ready {
        return Step::NotConfigured;
    }
    if clip.duration > max_secs {
        return Step::TooLong(max_secs);
    }
    if clip.file_size.is_some_and(|s| s > MAX_DOWNLOAD_BYTES) {
        return Step::TooBig;
    }
    Step::Fetch
}

pub fn step_reply(step: &Step) -> Option<String> {
    match step {
        Step::Ignore | Step::Fetch => None,
        Step::NotConfigured => Some(NOT_CONFIGURED.into()),
        Step::TooLong(max) => Some(format!(
            "Áudio muito longo (máx. {max} s). Pode resumir ou mandar por texto?"
        )),
        Step::TooBig => Some(TOO_BIG.into()),
    }
}

#[derive(Debug, PartialEq)]
pub enum FetchError {
    GetFile,
    Download,
    TooBig,
}

impl FetchError {
    pub fn kind(&self) -> &'static str {
        match self {
            FetchError::GetFile => "get_file",
            FetchError::Download => "download",
            FetchError::TooBig => "too_big",
        }
    }
}

pub trait TelegramFiles {
    fn file_path(&self, file_id: &str) -> impl Future<Output = Result<String, FetchError>> + Send;
    fn download(&self, path: &str) -> impl Future<Output = Result<Vec<u8>, FetchError>> + Send;
}

pub async fn fetch_clip<F: TelegramFiles>(files: &F, clip: &Clip) -> Result<Vec<u8>, FetchError> {
    let path = files.file_path(&clip.file_id).await?;
    let bytes = files.download(&path).await?;
    if bytes.len() as u64 > MAX_DOWNLOAD_BYTES {
        return Err(FetchError::TooBig);
    }
    Ok(bytes)
}

pub struct HttpFiles<'a> {
    pub http: &'a reqwest::Client,
    pub token: &'a str,
}

impl TelegramFiles for HttpFiles<'_> {
    async fn file_path(&self, file_id: &str) -> Result<String, FetchError> {
        let file: Value = telegram::call(
            self.http,
            self.token,
            "getFile",
            json!({ "file_id": file_id }),
        )
        .await
        .map_err(|_| FetchError::GetFile)?;
        file["file_path"]
            .as_str()
            .map(String::from)
            .ok_or(FetchError::GetFile)
    }

    async fn download(&self, path: &str) -> Result<Vec<u8>, FetchError> {
        let resp = self
            .http
            .get(format!("{FILE_API}/bot{}/{path}", self.token))
            .send()
            .await
            .map_err(|_| FetchError::Download)?;
        if !resp.status().is_success() {
            return Err(FetchError::Download);
        }
        if resp
            .content_length()
            .is_some_and(|len| len > MAX_DOWNLOAD_BYTES)
        {
            return Err(FetchError::TooBig);
        }
        resp.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|_| FetchError::Download)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct FakeFiles {
        path: Result<String, FetchError>,
        bytes: fn() -> Result<Vec<u8>, FetchError>,
        calls: AtomicUsize,
    }

    impl FakeFiles {
        fn ok(bytes: fn() -> Result<Vec<u8>, FetchError>) -> Self {
            Self {
                path: Ok("voice/file_1.oga".into()),
                bytes,
                calls: AtomicUsize::new(0),
            }
        }
    }

    impl TelegramFiles for FakeFiles {
        async fn file_path(&self, file_id: &str) -> Result<String, FetchError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            assert_eq!(file_id, "abc");
            match &self.path {
                Ok(p) => Ok(p.clone()),
                Err(_) => Err(FetchError::GetFile),
            }
        }

        async fn download(&self, path: &str) -> Result<Vec<u8>, FetchError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            assert_eq!(path, "voice/file_1.oga");
            (self.bytes)()
        }
    }

    fn clip(duration: u64) -> Clip {
        Clip {
            file_id: "abc".into(),
            duration,
            file_size: Some(12_000),
        }
    }

    fn block<T>(f: impl Future<Output = T>) -> T {
        tauri::async_runtime::block_on(f)
    }

    #[test]
    fn voz_valida_e_baixada_em_memoria() {
        assert_eq!(voice_step(Some("1"), "1", &clip(8), true, 60), Step::Fetch);
        let files = FakeFiles::ok(|| Ok(vec![1, 2, 3]));
        assert_eq!(block(fetch_clip(&files, &clip(8))), Ok(vec![1, 2, 3]));
        assert_eq!(files.calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn audio_longo_e_recusado_antes_de_baixar() {
        let step = voice_step(Some("1"), "1", &clip(61), true, 60);
        assert_eq!(step, Step::TooLong(60));
        assert_eq!(
            step_reply(&step).unwrap(),
            "Áudio muito longo (máx. 60 s). Pode resumir ou mandar por texto?"
        );
        assert_eq!(voice_step(Some("1"), "1", &clip(60), true, 60), Step::Fetch);
        assert_eq!(
            voice_step(Some("1"), "1", &clip(90), true, 120),
            Step::Fetch
        );
    }

    #[test]
    fn chat_nao_autorizado_e_ignorado() {
        assert_eq!(voice_step(Some("1"), "2", &clip(5), true, 60), Step::Ignore);
        assert_eq!(voice_step(None, "2", &clip(5), true, 60), Step::Ignore);
        assert_eq!(step_reply(&Step::Ignore), None);
    }

    #[test]
    fn sem_transcricao_configurada_avisa() {
        let step = voice_step(Some("1"), "1", &clip(5), false, 60);
        assert_eq!(step, Step::NotConfigured);
        assert_eq!(step_reply(&step).unwrap(), NOT_CONFIGURED);
    }

    #[test]
    fn arquivo_acima_do_limite_do_telegram() {
        let big = Clip {
            file_size: Some(MAX_DOWNLOAD_BYTES + 1),
            ..clip(30)
        };
        assert_eq!(voice_step(Some("1"), "1", &big, true, 60), Step::TooBig);
        let files = FakeFiles::ok(|| Ok(vec![0; MAX_DOWNLOAD_BYTES as usize + 1]));
        assert_eq!(
            block(fetch_clip(&files, &clip(30))),
            Err(FetchError::TooBig)
        );
    }

    #[test]
    fn falha_no_get_file() {
        let files = FakeFiles {
            path: Err(FetchError::GetFile),
            ..FakeFiles::ok(|| Ok(vec![1]))
        };
        assert_eq!(
            block(fetch_clip(&files, &clip(5))),
            Err(FetchError::GetFile)
        );
        assert_eq!(files.calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn falha_no_download() {
        let files = FakeFiles::ok(|| Err(FetchError::Download));
        assert_eq!(
            block(fetch_clip(&files, &clip(5))),
            Err(FetchError::Download)
        );
    }

    #[test]
    fn voice_e_audio_tem_o_mesmo_formato() {
        let voice: Clip = serde_json::from_value(
            json!({ "file_id": "abc", "file_unique_id": "u", "duration": 4, "mime_type": "audio/ogg", "file_size": 9000 }),
        )
        .unwrap();
        let audio: Clip = serde_json::from_value(
            json!({ "file_id": "abc", "file_unique_id": "u", "duration": 4, "title": "nota", "file_size": 9000 }),
        )
        .unwrap();
        assert_eq!(voice, audio);
        assert_eq!(voice_step(Some("1"), "1", &audio, true, 60), Step::Fetch);
    }
}
