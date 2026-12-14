use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_store::StoreExt;
use tokio::sync::oneshot;

use crate::agent::AGENT_EVENT;

const RESULT_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy)]
pub(crate) enum Origin<'a> {
    Telegram,
    Mcp(&'a str),
}

impl Origin<'_> {
    fn event(self, id: u64, cmds: Vec<Value>) -> Value {
        match self {
            Origin::Telegram => json!({ "id": id, "cmds": cmds, "source": "telegram" }),
            Origin::Mcp(agent) => {
                json!({ "id": id, "cmds": cmds, "source": "mcp", "agent": agent })
            }
        }
    }
}

#[derive(Default)]
pub struct Pending {
    next: AtomicU64,
    waiting: Mutex<HashMap<u64, oneshot::Sender<Value>>>,
}

#[tauri::command]
pub fn agent_result(state: tauri::State<'_, Pending>, id: u64, result: Value) {
    if let Some(tx) = state.waiting.lock().unwrap().remove(&id) {
        let _ = tx.send(result);
    }
}

pub(crate) fn all_tasks<R: Runtime>(app: &AppHandle<R>) -> Vec<Value> {
    app.store("tasks.json")
        .ok()
        .and_then(|s| s.get("tasks"))
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

// As regras ficam no TypeScript (applyCommands). O Rust emite o evento e espera o resultado
// do React num canal oneshot para poder responder no Telegram.
pub(crate) async fn dispatch<R: Runtime>(
    app: &AppHandle<R>,
    cmds: Vec<Value>,
    origin: Origin<'_>,
) -> Option<Value> {
    let pending = app.state::<Pending>();
    let id = pending.next.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = oneshot::channel();
    pending.waiting.lock().unwrap().insert(id, tx);

    if app.emit(AGENT_EVENT, origin.event(id, cmds)).is_err() {
        pending.waiting.lock().unwrap().remove(&id);
        return None;
    }
    let result = tokio::time::timeout(RESULT_TIMEOUT, rx).await;
    pending.waiting.lock().unwrap().remove(&id);
    result.ok()?.ok()
}
