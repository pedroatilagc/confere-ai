use std::future::Future;
use std::io;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use chrono::NaiveDate;
use interprocess::local_socket::tokio::{Listener, Stream, prelude::*};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, Runtime};
use tokio::io::BufReader;
use tokio::sync::Notify;
use tokio::task::JoinSet;

use crate::agent_loop::{log_event, step_status};
use crate::commands::{self, Origin};
use crate::ipc::{self, Day, ErrorKind, IpcError, Op, Request};
use crate::{ritual, telegram};

const MAX_CONNECTIONS: usize = 16;
const MAX_COMMANDS: usize = 50;
const MAX_CLIENT_NAME: usize = 64;
const READ_TIMEOUT: Duration = Duration::from_secs(5);
const RETRY_LISTEN: Duration = Duration::from_secs(5);
const ALLOWED_COMMANDS: [&str; 5] = [
    "add_task",
    "add_subtask",
    "set_task_status",
    "set_subtask_status",
    "move_task",
];
pub const TOOLS: [&str; 8] = [
    "list_tasks",
    "get_daily_review",
    "add_task",
    "add_subtasks",
    "set_task_status",
    "set_subtask_status",
    "move_task",
    "carry_over",
];

pub trait Backend: Clone + Send + Sync + 'static {
    fn enabled(&self) -> bool;
    fn read_only(&self) -> bool;
    fn today(&self) -> NaiveDate;
    fn tasks(&self) -> Vec<Value>;
    fn apply(&self, client: &str, cmds: Vec<Value>) -> impl Future<Output = Option<Value>> + Send;
    fn log(&self, entry: &McpLog);
}

#[derive(Clone, Debug, Serialize)]
pub struct McpLog {
    pub ts: i64,
    pub kind: &'static str,
    pub client: String,
    pub tool: &'static str,
    pub result: &'static str,
    pub error_kind: Option<ErrorKind>,
    pub latency_ms: u64,
}

struct AppBackend<R: Runtime>(AppHandle<R>);

impl<R: Runtime> Clone for AppBackend<R> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<R: Runtime> AppBackend<R> {
    fn flag(&self, key: &str) -> bool {
        telegram::config_value(&self.0, key)
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }
}

impl<R: Runtime> Backend for AppBackend<R> {
    fn enabled(&self) -> bool {
        self.flag("mcpEnabled")
    }

    fn read_only(&self) -> bool {
        self.flag("mcpReadOnly")
    }

    fn today(&self) -> NaiveDate {
        chrono::Local::now().date_naive()
    }

    fn tasks(&self) -> Vec<Value> {
        commands::all_tasks(&self.0)
    }

    async fn apply(&self, client: &str, cmds: Vec<Value>) -> Option<Value> {
        commands::dispatch(&self.0, cmds, Origin::Mcp(client)).await
    }

    fn log(&self, entry: &McpLog) {
        log_event(&self.0, entry.ts, entry);
    }
}

#[derive(Default)]
pub struct McpState {
    changed: Notify,
}

#[tauri::command]
pub fn mcp_reload(state: tauri::State<'_, McpState>) {
    state.changed.notify_one();
}

#[tauri::command]
pub fn mcp_executable() -> Result<String, String> {
    let appimage = std::env::var_os("APPIMAGE").filter(|_| cfg!(target_os = "linux"));
    executable(appimage.map(PathBuf::from), std::env::current_exe())
        .map(|path| path.to_string_lossy().into_owned())
        .map_err(|e| e.kind().to_string())
}

fn executable(appimage: Option<PathBuf>, current: io::Result<PathBuf>) -> io::Result<PathBuf> {
    appimage.map_or(current, Ok)
}

pub fn spawn<R: Runtime>(app: AppHandle<R>) {
    static APP_LOCK: OnceLock<std::fs::File> = OnceLock::new();

    app.manage(McpState::default());
    if let Ok(dir) = app.path().app_data_dir() {
        std::thread::spawn(move || match ipc::hold_app_lock(&dir) {
            Ok(file) => drop(APP_LOCK.set(file)),
            Err(e) => eprintln!("[mcp] lock: {}", e.kind()),
        });
    }
    tauri::async_runtime::spawn(async move {
        let endpoint = app
            .path()
            .app_data_dir()
            .map_err(io::Error::other)
            .and_then(|dir| ipc::endpoint(&app.config().identifier, &dir));
        let endpoint = match endpoint {
            Ok(endpoint) => endpoint,
            Err(e) => return eprintln!("[mcp] endpoint: {}", e.kind()),
        };
        let state = app.state::<McpState>();
        run(AppBackend(app.clone()), &endpoint, &state.changed).await;
    });
}

async fn run(backend: impl Backend, endpoint: &str, changed: &Notify) {
    loop {
        if !backend.enabled() {
            changed.notified().await;
            continue;
        }
        match ipc::listen(endpoint) {
            Ok(listener) => serve(&backend, listener, changed).await,
            Err(e) => {
                eprintln!("[mcp] listen: {}", e.kind());
                let _ = tokio::time::timeout(RETRY_LISTEN, changed.notified()).await;
            }
        }
    }
}

async fn serve(backend: &impl Backend, listener: Listener, changed: &Notify) {
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept(), if connections.len() < MAX_CONNECTIONS => match accepted {
                Ok(stream) => {
                    connections.spawn(connection(backend.clone(), stream));
                }
                Err(e) => {
                    eprintln!("[mcp] accept: {}", e.kind());
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
            },
            Some(_) = connections.join_next() => {}
            _ = changed.notified() => {
                if !backend.enabled() {
                    return;
                }
            }
        }
    }
}

async fn connection(backend: impl Backend, stream: Stream) {
    let mut reader = BufReader::new(&stream);
    let reply = match tokio::time::timeout(READ_TIMEOUT, ipc::read_line(&mut reader)).await {
        Ok(Ok(Some(line))) => answer(&backend, &line).await,
        Ok(Err(e)) if e.kind() == io::ErrorKind::InvalidData => {
            ipc::response(None, &Err(IpcError::invalid("pedido grande demais")))
        }
        _ => return,
    };
    let _ = ipc::write_line(&stream, &reply).await;
}

async fn answer(backend: &impl Backend, line: &[u8]) -> Value {
    let request: Request = match serde_json::from_slice(line) {
        Ok(request) => request,
        Err(_) => {
            let id = serde_json::from_slice::<Value>(line)
                .ok()
                .and_then(|v| v["id"].as_u64());
            return ipc::response(id, &Err(IpcError::invalid("pedido inválido")));
        }
    };
    let started = Instant::now();
    let client = client_name(&request.client);
    let internal = matches!(request.op, Op::GetTasks { .. });
    let result = execute(backend, &client, request.op).await;
    if !internal {
        backend.log(&McpLog {
            ts: chrono::Utc::now().timestamp_millis(),
            kind: "mcp",
            client,
            tool: tool_name(&request.tool),
            result: outcome(&result),
            error_kind: result.as_ref().err().map(|e| e.kind),
            latency_ms: started.elapsed().as_millis() as u64,
        });
    }
    ipc::response(Some(request.id), &result)
}

async fn execute(backend: &impl Backend, client: &str, op: Op) -> Result<Value, IpcError> {
    if !backend.enabled() {
        return Err(IpcError::disabled());
    }
    let today = backend.today();
    match op {
        Op::ListTasks { day } => Ok(tasks_on(&backend.tasks(), date_key(day, today))),
        Op::GetDailyReview => Ok(review(&backend.tasks(), today)),
        Op::GetTasks { ids } => {
            let tasks = backend.tasks();
            Ok(ids
                .iter()
                .filter_map(|id| tasks.iter().find(|t| t["id"] == id.as_str()))
                .map(task_view)
                .collect())
        }
        Op::Apply { cmds } => {
            if backend.read_only() {
                return Err(IpcError::read_only());
            }
            check_commands(&cmds)?;
            backend
                .apply(client, cmds)
                .await
                .ok_or_else(IpcError::timeout)
        }
    }
}

fn check_commands(cmds: &[Value]) -> Result<(), IpcError> {
    if cmds.is_empty() || cmds.len() > MAX_COMMANDS {
        return Err(IpcError::invalid(format!(
            "envie de 1 a {MAX_COMMANDS} comandos por vez"
        )));
    }
    let known = |c: &Value| {
        c["type"]
            .as_str()
            .is_some_and(|t| ALLOWED_COMMANDS.contains(&t))
    };
    if cmds.iter().all(known) {
        Ok(())
    } else {
        Err(IpcError::invalid("comando desconhecido"))
    }
}

pub fn date_key(day: Day, today: NaiveDate) -> String {
    let date = match day {
        Day::Today => today,
        Day::Tomorrow => today.succ_opt().unwrap_or(today),
    };
    date.format("%Y-%m-%d").to_string()
}

fn tasks_on(all: &[Value], date: String) -> Value {
    let mut tasks: Vec<&Value> = all
        .iter()
        .filter(|t| t["date"].as_str() == Some(date.as_str()))
        .collect();
    let order = |t: &Value| t["order"].as_f64().unwrap_or(0.0);
    tasks.sort_by(|a, b| order(a).total_cmp(&order(b)));
    tasks.into_iter().map(task_view).collect()
}

fn task_view(task: &Value) -> Value {
    let subtasks: Vec<Value> = task["subtasks"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| json!({ "id": s["id"], "text": s["text"], "status": step_status(s) }))
        .collect();
    json!({
        "id": task["id"],
        "text": task["text"],
        "date": task["date"],
        "status": task["status"],
        "order": task["order"],
        "source": task["source"].as_str().unwrap_or("app"),
        "has_note": task["note"].is_object(),
        "subtasks": subtasks,
    })
}

fn review(tasks: &[Value], today: NaiveDate) -> Value {
    let summary = ritual::summarize(tasks, today);
    let pending: Vec<Value> = summary
        .pending
        .iter()
        .map(|p| {
            let (done, total) = p.steps.unwrap_or_default();
            json!({ "id": p.id, "text": p.text, "steps_done": done, "steps_total": total })
        })
        .collect();
    json!({
        "done": summary.done,
        "total": summary.total,
        "pending": pending,
        "tomorrow": summary.tomorrow,
        "older_pending": summary.older_pending,
    })
}

fn client_name(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_CLIENT_NAME)
        .collect()
}

fn tool_name(raw: &str) -> &'static str {
    TOOLS
        .into_iter()
        .find(|tool| *tool == raw)
        .unwrap_or("unknown")
}

fn outcome(result: &Result<Value, IpcError>) -> &'static str {
    let count = |v: &Value, key: &str| v[key].as_array().map_or(0, Vec::len);
    match result {
        Err(_) => "error",
        Ok(v) if count(v, "rejected") == 0 => "ok",
        Ok(v) if count(v, "applied") == 0 => "rejected",
        Ok(_) => "partial",
    }
}

#[cfg(test)]
#[path = "ipc_server_tests.rs"]
mod tests;
