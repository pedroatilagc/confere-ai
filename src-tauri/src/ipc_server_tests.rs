use super::*;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::AsyncWriteExt;

#[derive(Default)]
struct Fake {
    disabled: AtomicBool,
    read_only: AtomicBool,
    silent: AtomicBool,
    received: Mutex<Vec<(String, Vec<Value>)>>,
    logs: Mutex<Vec<String>>,
}

impl Backend for Arc<Fake> {
    fn enabled(&self) -> bool {
        !self.disabled.load(Ordering::SeqCst)
    }

    fn read_only(&self) -> bool {
        self.read_only.load(Ordering::SeqCst)
    }

    fn today(&self) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 13).unwrap()
    }

    fn tasks(&self) -> Vec<Value> {
        vec![
            json!({ "id": "t2", "text": "segunda", "date": "2026-12-13", "status": "todo", "order": 2, "source": "mcp" }),
            json!({ "id": "t1", "text": "primeira", "date": "2026-12-13", "status": "doing", "order": 1,
                "note": { "doc": {}, "text": "segredo da nota" },
                "subtasks": [
                    { "id": "s1", "text": "a", "done": true, "order": 1 },
                    { "id": "s2", "text": "b", "done": false, "doing": true, "order": 2 }
                ] }),
            json!({ "id": "t3", "text": "terceira", "date": "2026-12-14", "status": "todo", "order": 1 }),
            json!({ "id": "t0", "text": "antiga", "date": "2026-12-11", "status": "todo", "order": 1 }),
        ]
    }

    async fn apply(&self, client: &str, cmds: Vec<Value>) -> Option<Value> {
        self.received
            .lock()
            .unwrap()
            .push((client.into(), cmds.clone()));
        (!self.silent.load(Ordering::SeqCst)).then(|| json!({ "applied": cmds, "rejected": [] }))
    }

    fn log(&self, entry: &McpLog) {
        self.logs
            .lock()
            .unwrap()
            .push(serde_json::to_string(entry).unwrap());
    }
}

struct Server {
    backend: Arc<Fake>,
    endpoint: String,
    changed: Arc<Notify>,
    task: tokio::task::JoinHandle<()>,
}

impl Server {
    async fn start(backend: Fake) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let backend = Arc::new(backend);
        let changed = Arc::new(Notify::new());
        let id = format!(
            "cai-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        );
        let endpoint = ipc::endpoint(&id, &std::env::temp_dir().join(&id)).unwrap();
        let (b, e, c) = (backend.clone(), endpoint.clone(), changed.clone());
        let task = tokio::spawn(async move { run(b, &e, &c).await });
        let server = Self {
            backend,
            endpoint,
            changed,
            task,
        };
        if server.backend.enabled() {
            server.wait_open(true).await;
        }
        server
    }

    async fn open(&self) -> bool {
        ipc::connect(&self.endpoint).await.is_ok()
    }

    async fn wait_open(&self, expected: bool) {
        for _ in 0..100 {
            if self.open().await == expected {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("servidor não chegou ao estado aberto={expected}");
    }

    async fn call(&self, tool: &str, op: Op) -> Result<Value, IpcError> {
        let request = Request {
            id: 1,
            client: "claude-code".into(),
            tool: tool.into(),
            op,
        };
        ipc::call(&self.endpoint, &request).await
    }

    async fn raw(&self, line: &[u8]) -> Value {
        let stream = ipc::connect(&self.endpoint).await.unwrap();
        let mut writer = &stream;
        writer.write_all(line).await.unwrap();
        let reply = ipc::read_line(&mut BufReader::new(&stream)).await.unwrap();
        serde_json::from_slice(&reply.unwrap()).unwrap()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn block_on<F: Future>(f: F) -> F::Output {
    tauri::async_runtime::block_on(f)
}

fn add(text: &str) -> Op {
    Op::Apply {
        cmds: vec![json!({ "type": "add_task", "text": text, "date": "2026-12-13" })],
    }
}

#[test]
fn lista_as_tarefas_do_dia_sem_o_texto_da_nota() {
    block_on(async {
        let server = Server::start(Fake::default()).await;
        let op = Op::ListTasks { day: Day::Today };
        let tasks = server.call("list_tasks", op).await.unwrap();
        assert_eq!(tasks.as_array().unwrap().len(), 2);
        assert_eq!(tasks[0]["id"], "t1");
        assert_eq!(tasks[0]["has_note"], true);
        assert_eq!(tasks[0]["source"], "app");
        assert_eq!(tasks[0]["subtasks"][1]["status"], "doing");
        assert_eq!(tasks[1]["source"], "mcp");
        assert!(!tasks.to_string().contains("segredo"));

        let op = Op::ListTasks { day: Day::Tomorrow };
        let tasks = server.call("list_tasks", op).await.unwrap();
        assert_eq!(tasks[0]["id"], "t3");
    });
}

#[test]
fn resumo_do_dia_e_busca_por_id() {
    block_on(async {
        let server = Server::start(Fake::default()).await;
        let review = server.call("get_daily_review", Op::GetDailyReview).await;
        let review = review.unwrap();
        assert_eq!(review["done"], 0);
        assert_eq!(review["total"], 2);
        assert_eq!(review["pending"][0]["steps_total"], 2);
        assert_eq!(review["tomorrow"], json!(["terceira"]));
        assert_eq!(review["older_pending"], 1);

        let ids = vec!["t3".into(), "nao-existe".into(), "t1".into()];
        let found = server.call("", Op::GetTasks { ids }).await.unwrap();
        assert_eq!(found[0]["id"], "t3");
        assert_eq!(found[1]["id"], "t1");
        assert_eq!(server.backend.logs.lock().unwrap().len(), 1);
    });
}

#[test]
fn escrita_passa_o_agente_e_o_log_nao_tem_conteudo() {
    block_on(async {
        let server = Server::start(Fake::default()).await;
        let result = server.call("add_task", add("comprar pão")).await.unwrap();
        assert_eq!(result["applied"][0]["text"], "comprar pão");
        let client = server.backend.received.lock().unwrap()[0].0.clone();
        assert_eq!(client, "claude-code");
        let logs = server.backend.logs.lock().unwrap().join("\n");
        assert!(
            logs.contains(r#""tool":"add_task","result":"ok""#),
            "{logs}"
        );
        assert!(!logs.contains("pão"));
    });
}

#[test]
fn somente_leitura_recusa_escrita_e_permite_leitura() {
    block_on(async {
        let server = Server::start(Fake::default()).await;
        server.backend.read_only.store(true, Ordering::SeqCst);
        let error = server.call("add_task", add("x")).await.unwrap_err();
        assert_eq!(error, IpcError::read_only());
        assert!(server.backend.received.lock().unwrap().is_empty());
        assert!(server.call("", Op::GetDailyReview).await.is_ok());
    });
}

#[test]
fn desligado_nao_escuta_e_desligar_derruba_as_conexoes() {
    block_on(async {
        let server = Server::start(Fake {
            disabled: AtomicBool::new(true),
            ..Fake::default()
        })
        .await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(!server.open().await);
        let error = server.call("", Op::GetDailyReview).await.unwrap_err();
        assert_eq!(error.kind, ErrorKind::Unavailable);

        server.backend.disabled.store(false, Ordering::SeqCst);
        server.changed.notify_one();
        server.wait_open(true).await;

        let idle = ipc::connect(&server.endpoint).await.unwrap();
        server.backend.disabled.store(true, Ordering::SeqCst);
        server.changed.notify_one();
        server.wait_open(false).await;
        let mut reader = BufReader::new(&idle);
        let closed = tokio::time::timeout(Duration::from_secs(2), ipc::read_line(&mut reader));
        assert!(!matches!(closed.await.unwrap(), Ok(Some(_))));
    });
}

#[test]
fn desligado_durante_a_conexao_recusa_o_pedido() {
    block_on(async {
        let server = Server::start(Fake::default()).await;
        server.backend.disabled.store(true, Ordering::SeqCst);
        let error = server.call("", Op::GetDailyReview).await.unwrap_err();
        assert_eq!(error, IpcError::disabled());
    });
}

#[test]
fn app_que_nao_responde_vira_timeout() {
    block_on(async {
        let server = Server::start(Fake::default()).await;
        server.backend.silent.store(true, Ordering::SeqCst);
        let error = server.call("add_task", add("x")).await.unwrap_err();
        assert_eq!(error, IpcError::timeout());
        let logs = server.backend.logs.lock().unwrap().join("");
        assert!(logs.contains(r#""error_kind":"timeout""#), "{logs}");
    });
}

#[test]
fn pedidos_invalidos_sao_recusados_sem_derrubar_o_servidor() {
    block_on(async {
        let server = Server::start(Fake::default()).await;
        let reply = server.raw(b"isto nao e json\n").await;
        assert_eq!(reply["error"]["kind"], "invalid");
        let reply = server.raw(b"{\"id\":9,\"op\":\"apagar_tudo\"}\n").await;
        assert_eq!(reply["id"], 9);
        assert_eq!(reply["error"]["kind"], "invalid");
        let reply = server.raw(&vec![b'a'; ipc::MAX_LINE + 1]).await;
        assert_eq!(reply["error"]["message"], "pedido grande demais");

        let batch = |cmds| server.call("", Op::Apply { cmds });
        let delete = vec![json!({ "type": "remove_task", "taskId": "t1" })];
        let many = vec![json!({ "type": "add_task" }); MAX_COMMANDS + 1];
        for cmds in [delete, vec![], many] {
            assert_eq!(batch(cmds).await.unwrap_err().kind, ErrorKind::Invalid);
        }
        assert!(server.backend.received.lock().unwrap().is_empty());
        assert!(server.call("", Op::GetDailyReview).await.is_ok());
    });
}

#[test]
fn atende_varios_clientes_ao_mesmo_tempo() {
    block_on(async {
        let server = Arc::new(Server::start(Fake::default()).await);
        let mut calls = JoinSet::new();
        for i in 0..10 {
            let server = server.clone();
            calls.spawn(async move { server.call("add_task", add(&i.to_string())).await });
        }
        while let Some(result) = calls.join_next().await {
            result.unwrap().unwrap();
        }
        assert_eq!(server.backend.received.lock().unwrap().len(), 10);
    });
}

#[test]
fn conexao_fecha_depois_da_resposta_e_o_excesso_espera_a_vez() {
    block_on(async {
        let server = Server::start(Fake::default()).await;
        let mut idle = Vec::new();
        for _ in 0..MAX_CONNECTIONS {
            idle.push(ipc::connect(&server.endpoint).await.unwrap());
        }
        let waiting = server.call("", Op::GetDailyReview);
        let release = async {
            tokio::time::sleep(Duration::from_millis(200)).await;
            idle.clear();
        };
        let (result, ()) = tokio::join!(waiting, release);
        assert!(result.is_ok());

        let stream = ipc::connect(&server.endpoint).await.unwrap();
        let mut writer = &stream;
        writer
            .write_all(b"{\"id\":1,\"op\":\"get_daily_review\"}\n")
            .await
            .unwrap();
        let mut reader = BufReader::new(&stream);
        assert!(ipc::read_line(&mut reader).await.unwrap().is_some());
        let end = tokio::time::timeout(Duration::from_secs(2), ipc::read_line(&mut reader));
        assert!(!matches!(end.await.unwrap(), Ok(Some(_))));
    });
}

#[test]
fn nomes_recebidos_sao_limpos_antes_do_log() {
    assert_eq!(client_name("  claude\n-code "), "claude-code");
    assert_eq!(client_name(&"x".repeat(200)).len(), MAX_CLIENT_NAME);
    assert_eq!(tool_name("comprar pão"), "unknown");
}

#[test]
fn appimage_usa_o_arquivo_fixo_e_nao_a_pasta_temporaria() {
    let mounted = || Ok(PathBuf::from("/tmp/.mount_abc/usr/bin/confereai"));
    let fixed = PathBuf::from("/home/ana/ConfereAi.AppImage");
    assert_eq!(executable(Some(fixed.clone()), mounted()).unwrap(), fixed);
    assert_eq!(executable(None, mounted()).unwrap(), mounted().unwrap());
}
