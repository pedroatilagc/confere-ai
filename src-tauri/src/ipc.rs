use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;
use std::time::Duration;

use interprocess::local_socket::tokio::{Listener, Stream, prelude::*};
use interprocess::local_socket::{ListenerOptions, Name};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

pub const MAX_LINE: usize = 256 * 1024;
pub const LOCK_FILE: &str = "app.lock";
#[cfg(unix)]
const SOCKET_FILE: &str = "mcp.sock";
#[cfg(unix)]
const MAX_SOCKET_PATH: usize = 103;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const REPLY_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Day {
    Today,
    Tomorrow,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    ListTasks { day: Day },
    GetDailyReview,
    GetTasks { ids: Vec<String> },
    Apply { cmds: Vec<Value> },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Request {
    pub id: u64,
    #[serde(default)]
    pub client: String,
    #[serde(default)]
    pub tool: String,
    #[serde(flatten)]
    pub op: Op,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    Unavailable,
    Disabled,
    ReadOnly,
    Invalid,
    Timeout,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct IpcError {
    pub kind: ErrorKind,
    pub message: String,
}

impl IpcError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Invalid, message)
    }

    pub fn unavailable() -> Self {
        Self::new(
            ErrorKind::Unavailable,
            "O ConfereAí não está aberto. Abra o app e tente de novo.",
        )
    }

    pub fn disabled() -> Self {
        Self::new(
            ErrorKind::Disabled,
            "O acesso MCP está desligado nas Configurações do ConfereAí.",
        )
    }

    pub fn read_only() -> Self {
        Self::new(
            ErrorKind::ReadOnly,
            "O ConfereAí está em modo somente leitura.",
        )
    }

    pub fn timeout() -> Self {
        Self::new(
            ErrorKind::Timeout,
            "O ConfereAí não respondeu. A mudança pode ter sido aplicada: confira com list_tasks antes de repetir.",
        )
    }
}

pub fn response(id: Option<u64>, result: &Result<Value, IpcError>) -> Value {
    match result {
        Ok(value) => json!({ "id": id, "ok": value }),
        Err(error) => json!({ "id": id, "error": error }),
    }
}

pub async fn read_line(reader: &mut (impl AsyncBufRead + Unpin)) -> io::Result<Option<Vec<u8>>> {
    let mut line = Vec::new();
    let read = reader
        .take(MAX_LINE as u64 + 1)
        .read_until(b'\n', &mut line)
        .await?;
    if read == 0 {
        return Ok(None);
    }
    if line.len() > MAX_LINE {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "linha longa"));
    }
    Ok(Some(line))
}

pub async fn write_line(stream: &Stream, value: &Value) -> io::Result<()> {
    let mut writer = stream;
    let mut line = value.to_string().into_bytes();
    line.push(b'\n');
    writer.write_all(&line).await?;
    writer.flush().await
}

pub async fn connect(endpoint: &str) -> io::Result<Stream> {
    tokio::time::timeout(CONNECT_TIMEOUT, Stream::connect(name(endpoint)?))
        .await
        .unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))
}

pub async fn call(endpoint: &str, request: &Request) -> Result<Value, IpcError> {
    let stream = connect(endpoint)
        .await
        .map_err(|_| IpcError::unavailable())?;
    tokio::time::timeout(REPLY_TIMEOUT, exchange(&stream, request))
        .await
        .unwrap_or_else(|_| Err(IpcError::timeout()))
}

async fn exchange(stream: &Stream, request: &Request) -> Result<Value, IpcError> {
    let value = serde_json::to_value(request).map_err(|_| IpcError::invalid("pedido inválido"))?;
    write_line(stream, &value)
        .await
        .map_err(|_| IpcError::unavailable())?;
    let line = read_line(&mut BufReader::new(stream))
        .await
        .ok()
        .flatten()
        .ok_or_else(IpcError::timeout)?;
    let mut reply: Value =
        serde_json::from_slice(&line).map_err(|_| IpcError::invalid("resposta inválida"))?;
    match serde_json::from_value::<IpcError>(reply["error"].take()) {
        Ok(error) => Err(error),
        Err(_) => Ok(reply["ok"].take()),
    }
}

#[cfg(windows)]
pub fn endpoint(app_id: &str, _data_dir: &Path) -> io::Result<String> {
    Ok(format!("{app_id}.mcp.{}", user_id()?))
}

#[cfg(unix)]
pub fn endpoint(_app_id: &str, data_dir: &Path) -> io::Result<String> {
    let path = data_dir.join(SOCKET_FILE).into_os_string();
    if path.len() > MAX_SOCKET_PATH {
        return Err(io::ErrorKind::InvalidFilename.into());
    }
    path.into_string()
        .map_err(|_| io::ErrorKind::InvalidFilename.into())
}

#[cfg(windows)]
fn name(endpoint: &str) -> io::Result<Name<'_>> {
    endpoint.to_ns_name::<interprocess::local_socket::GenericNamespaced>()
}

#[cfg(unix)]
fn name(endpoint: &str) -> io::Result<Name<'_>> {
    endpoint.to_fs_name::<interprocess::local_socket::GenericFilePath>()
}

#[cfg(windows)]
pub fn listen(endpoint: &str) -> io::Result<Listener> {
    use interprocess::os::windows::local_socket::ListenerOptionsExt;
    use interprocess::os::windows::security_descriptor::SecurityDescriptor;

    let sddl = widestring::U16CString::from_str(sddl(&user_id()?)).map_err(io::Error::other)?;
    ListenerOptions::new()
        .name(name(endpoint)?)
        .security_descriptor(SecurityDescriptor::deserialize(&sddl)?)
        .create_tokio()
}

#[cfg(unix)]
pub fn listen(endpoint: &str) -> io::Result<Listener> {
    use std::fs::{Permissions, create_dir_all, remove_file, set_permissions};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixStream;

    let path = Path::new(endpoint);
    let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    create_dir_all(dir)?;
    set_permissions(dir, Permissions::from_mode(0o700))?;
    if UnixStream::connect(path).is_ok() {
        return Err(io::ErrorKind::AddrInUse.into());
    }
    match remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let listener = ListenerOptions::new()
        .name(name(endpoint)?)
        .create_tokio()?;
    set_permissions(path, Permissions::from_mode(0o600))?;
    Ok(listener)
}

#[cfg(windows)]
fn sddl(sid: &str) -> String {
    format!("D:P(A;;GA;;;{sid})")
}

#[cfg(windows)]
pub fn user_id() -> io::Result<String> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree};
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut buffer = [0u64; 32];
        let mut size = 0;
        let read = GetTokenInformation(
            token,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            size_of_val(&buffer) as u32,
            &mut size,
        );
        let read_error = io::Error::last_os_error();
        CloseHandle(token);
        if read == 0 {
            return Err(read_error);
        }
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        let mut text = null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut text) == 0 {
            return Err(io::Error::last_os_error());
        }
        let sid = widestring::U16CStr::from_ptr_str(text).to_string_lossy();
        LocalFree(text.cast());
        Ok(sid)
    }
}

pub fn hold_app_lock(dir: &Path) -> io::Result<File> {
    std::fs::create_dir_all(dir)?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(LOCK_FILE))?;
    file.lock()?;
    Ok(file)
}

pub fn app_is_running(dir: &Path) -> bool {
    File::open(dir.join(LOCK_FILE)).is_ok_and(|file| {
        matches!(
            file.try_lock_shared(),
            Err(std::fs::TryLockError::WouldBlock)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pedido_vai_e_volta_em_uma_linha() {
        let text = r#"{"id":7,"client":"claude-code","tool":"list_tasks","op":"list_tasks","day":"today"}"#;
        let request: Request = serde_json::from_str(text).unwrap();
        assert_eq!(request.op, Op::ListTasks { day: Day::Today });
        let back = serde_json::to_value(&request).unwrap();
        assert_eq!(back, serde_json::from_str::<Value>(text).unwrap());
    }

    #[cfg(windows)]
    #[test]
    fn acl_so_libera_o_usuario_atual() {
        let sid = user_id().unwrap();
        assert!(sid.starts_with("S-1-5-"), "{sid}");
        assert_eq!(sddl(&sid), format!("D:P(A;;GA;;;{sid})"));
        assert!(endpoint("app", Path::new("")).unwrap().ends_with(&sid));
    }

    #[cfg(unix)]
    mod unix {
        use super::*;
        use std::fs::{metadata, remove_dir_all};
        use std::os::unix::fs::PermissionsExt;
        use std::path::PathBuf;

        fn temp(name: &str) -> PathBuf {
            let dir = std::env::temp_dir().join(format!("cai-{name}-{}", std::process::id()));
            let _ = remove_dir_all(&dir);
            dir
        }

        #[test]
        fn socket_so_abre_para_o_dono() {
            tauri::async_runtime::block_on(async {
                let dir = temp("perm");
                let endpoint = endpoint("app", &dir).unwrap();
                let listener = listen(&endpoint).unwrap();
                let mode = |path: &Path| metadata(path).unwrap().permissions().mode() & 0o777;
                assert_eq!(mode(&dir), 0o700);
                assert_eq!(mode(Path::new(&endpoint)), 0o600);
                drop(listener);
                remove_dir_all(dir).unwrap();
            });
        }

        #[test]
        fn troca_socket_abandonado_mas_nao_toma_um_em_uso() {
            tauri::async_runtime::block_on(async {
                let dir = temp("stale");
                std::fs::create_dir_all(&dir).unwrap();
                let endpoint = endpoint("app", &dir).unwrap();
                drop(std::os::unix::net::UnixListener::bind(&endpoint).unwrap());
                assert!(Path::new(&endpoint).exists());
                let listener = listen(&endpoint).unwrap();
                assert_eq!(
                    listen(&endpoint).unwrap_err().kind(),
                    io::ErrorKind::AddrInUse
                );
                assert!(connect(&endpoint).await.is_ok());
                drop(listener);
                remove_dir_all(dir).unwrap();
            });
        }

        #[test]
        fn caminho_longo_demais_da_erro() {
            let base = Path::new("/Users/nome/Library/Application Support");
            assert!(endpoint("app", &base.join(crate::mcp::APP_ID)).is_ok());
            assert!(endpoint("app", &base.join("x".repeat(80))).is_err());
        }
    }

    #[test]
    fn lock_mostra_se_o_app_esta_aberto() {
        let dir = std::env::temp_dir().join(format!("confereai-lock-{}", std::process::id()));
        assert!(!app_is_running(&dir));
        let held = hold_app_lock(&dir).unwrap();
        assert!(app_is_running(&dir));
        drop(held);
        assert!(!app_is_running(&dir));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
