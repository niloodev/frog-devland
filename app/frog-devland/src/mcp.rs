//! Ferramentas MCP do app: `devland_*` (leitura do sistema; o que é caro ou vivo lê-se aqui, na thread
//! `devland-mcp`; o que a ilha Dev já tem vem da UI) e `tasks_*` (Task Land: a UI é a dona do store).
//! A ida e volta com a UI é `Msg::Mcp(Pending)` com resposta por canal (teto de 10 s).
use crate::Msg;
use frog_devland_mcp::{Content, Provider};
use iced::futures::channel::mpsc::UnboundedSender;
use iced::futures::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

/// O que a UI precisa responder.
#[derive(Debug, Clone)]
pub enum Req {
    /// Ferramenta `tasks_*` de JSON.
    Tasks(String, Value),
    /// Nome do PNG `index` da tarefa + pasta de dados.
    TaskImage(u64, usize),
    /// Pasta de dados da Task Land.
    DataDir,
    /// Acrescentar `![](img/<nome>)` à tarefa.
    AppendImage(u64, String),
    /// Arquivar: o `.md` da tarefa (`task` = id ou chave F-n) e a pasta, para gravar fora da UI.
    ArchiveRender(Value),
    /// Arquivar: o `.md` já gravado; tirar a tarefa do quadro.
    ArchiveApply(u64),
    /// Seção da ilha Dev.
    Dev(String),
    /// Ilhas e áreas.
    Layout,
}

type Reply = std::sync::mpsc::SyncSender<Result<Value, String>>;

/// Pedido à UI com o canal da resposta.
#[derive(Clone)]
pub struct Pending {
    /// Pedido.
    pub req: Req,
    reply: Arc<Mutex<Option<Reply>>>,
}

impl std::fmt::Debug for Pending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pending({:?})", self.req)
    }
}

impl Pending {
    /// Responde (uma vez).
    pub fn respond(&self, r: Result<Value, String>) {
        if let Some(tx) = self.reply.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() {
            let _ = tx.try_send(r);
        }
    }
}

struct App {
    ui: UnboundedSender<Pending>,
    tools: Vec<Value>,
}

fn obj(props: Value) -> Value {
    json!({ "type": "object", "properties": props, "additionalProperties": false })
}

fn devland_tools() -> Vec<Value> {
    let t = |name: &str, desc: &str, schema: Value| json!({ "name": name, "description": desc, "inputSchema": schema });
    vec![
        t("devland_get_system", "CPU, RAM, GPU, VRAM (amostra da ilha Dev, com histórico de CPU) e espaço livre no C:.", obj(json!({}))),
        t("devland_get_wsl", "WSL: distro configurada, VM e distro rodando, memória, versões, disco e ferramentas da distro.", obj(json!({}))),
        t("devland_get_docker", "Containers do Docker (no WSL): estado, imagem, portas e projeto do compose.", obj(json!({}))),
        t("devland_get_android", "Android: Studio aberto, AVDs e emuladores rodando.", obj(json!({}))),
        t("devland_get_projects", "Pastas de projetos (Windows/WSL) e a listagem aberta na aba Projetos, com branch do git.", obj(json!({}))),
        t("devland_get_cleanup", "Limpeza: espaço do C:, tamanho dos caches, dos emuladores e a última limpeza.", obj(json!({}))),
        t("devland_get_dev_tools", "Ferramentas de desenvolvimento no PATH do Windows (versões) e variáveis de ambiente (sem o PATH).", obj(json!({}))),
        t(
            "devland_list_processes",
            "Processos agrupados por executável, com CPU (medida em ~0,6 s) e memória.",
            obj(json!({ "sort": { "type": "string", "enum": ["cpu", "memory"] }, "limit": { "type": "integer", "description": "padrão 25, máx. 200" }, "name": { "type": "string", "description": "filtra pelo nome do .exe" } })),
        ),
        t("devland_list_services", "Serviços do Windows (em execução por padrão).", obj(json!({ "all": { "type": "boolean", "description": "inclui os parados" }, "name": { "type": "string", "description": "filtra por nome" } }))),
        t("devland_list_windows", "Janelas abertas na barra de tarefas e apps na bandeja.", obj(json!({}))),
        t("devland_list_ports", "Portas TCP em escuta e o processo dono.", obj(json!({}))),
        t("devland_get_layout", "Ilhas do Frog Devland e as células que ocupam na grade 12×8.", obj(json!({}))),
    ]
}

impl App {
    fn ask(&self, req: Req) -> Result<Value, String> {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        self.ui.unbounded_send(Pending { req, reply: Arc::new(Mutex::new(Some(tx))) }).map_err(|_| "Frog Devland encerrando".to_owned())?;
        rx.recv_timeout(std::time::Duration::from_secs(10)).map_err(|_| "a interface não respondeu a tempo".to_owned())?
    }

    /// Id numérico do `task` dos argumentos (id ou chave `F-12`), checando que a tarefa existe.
    fn task_id(&self, args: &Value) -> Result<u64, String> {
        let task = args.get("task").ok_or("falta `task`")?;
        let v = self.ask(Req::Tasks("tasks_get_task".into(), json!({ "task": task })))?;
        v.get("id").and_then(Value::as_u64).ok_or_else(|| "tarefa não encontrada".into())
    }
}

fn gib(b: u64) -> f64 {
    (b as f64 / (1024.0 * 1024.0 * 1024.0) * 100.0).round() / 100.0
}

fn processes(args: &Value) -> Value {
    use std::collections::BTreeMap;
    let mut s = frog_devland_win::procs::ProcSampler::new();
    let _ = s.sample();
    std::thread::sleep(std::time::Duration::from_millis(600));
    let list = s.sample();
    let filter = args.get("name").and_then(Value::as_str).map(str::to_lowercase);
    /// CPU somada, memória somada, PIDs.
    type Group = (f32, u64, Vec<u32>);
    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    for p in list.iter().filter(|p| filter.as_ref().is_none_or(|f| p.name.to_lowercase().contains(f))) {
        let g = groups.entry(p.name.clone()).or_default();
        g.0 += p.cpu;
        g.1 += p.mem;
        g.2.push(p.pid);
    }
    let mut v: Vec<(String, Group)> = groups.into_iter().collect();
    if args.get("sort").and_then(Value::as_str) == Some("memory") {
        v.sort_by_key(|g| std::cmp::Reverse(g.1.1));
    } else {
        v.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
    }
    let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(25).clamp(1, 200) as usize;
    json!({
        "count": v.len(),
        "processes": v.into_iter().take(limit).map(|(n, (cpu, mem, pids))| json!({ "exe": n, "cpu_percent": (f64::from(cpu) * 1000.0).round() / 10.0, "memory_mib": mem / (1024 * 1024), "pids": pids })).collect::<Vec<_>>(),
    })
}

fn services(args: &Value) -> Value {
    let all = args.get("all").and_then(Value::as_bool).unwrap_or(false);
    let filter = args.get("name").and_then(Value::as_str).map(str::to_lowercase);
    let v: Vec<Value> = frog_devland_win::services::list()
        .into_iter()
        .filter(|s| all || s.pid != 0)
        .filter(|s| filter.as_ref().is_none_or(|f| s.name.to_lowercase().contains(f) || s.display.to_lowercase().contains(f)))
        .take(500)
        .map(|s| json!({ "name": s.name, "display": s.display, "state": format!("{:?}", s.state), "pid": s.pid }))
        .collect();
    json!({ "count": v.len(), "services": v })
}

fn windows() -> Value {
    let wins = frog_devland_win::apps::list();
    let skip: Vec<std::path::PathBuf> = wins.iter().filter_map(|w| w.exe.clone()).collect();
    let tray = frog_devland_win::tray::running(&skip);
    json!({
        "windows": wins.iter().map(|w| json!({ "title": w.title, "exe": w.exe.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()), "pid": w.pid, "minimized": w.minimized, "maximized": w.maximized })).collect::<Vec<_>>(),
        "tray": tray.iter().map(|t| json!({ "exe": t.exe.file_name().map(|n| n.to_string_lossy().into_owned()), "pid": t.pid })).collect::<Vec<_>>(),
    })
}

fn ports() -> Value {
    let ps = frog_devland_win::tools::listening_ports();
    let pids: Vec<u32> = ps.iter().map(|p| p.1).collect();
    let names = frog_devland_win::sysinfo::process_names(&pids);
    json!({ "ports": ps.iter().map(|(port, pid)| json!({ "port": port, "pid": pid, "process": names.iter().find(|(p, _)| p == pid).map(|(_, n)| n.clone()) })).collect::<Vec<_>>() })
}

fn disk_c() -> Value {
    let root = frog_devland_win::system::windows_dir().and_then(|w| w.ancestors().last()).map(std::path::Path::to_path_buf);
    match root.and_then(|r| frog_devland_win::tools::disk_space(&r)) {
        Some((free, total)) => json!({ "free_gib": gib(free), "total_gib": gib(total) }),
        None => Value::Null,
    }
}

impl Provider for App {
    fn tools(&self) -> Vec<Value> {
        self.tools.clone()
    }

    fn call(&self, name: &str, args: &Value) -> Result<Content, String> {
        let arg = |k: &str| args.get(k).and_then(Value::as_u64);
        let v = match name {
            "devland_get_system" => {
                let mut v = self.ask(Req::Dev("system".into()))?;
                v["disk_c"] = disk_c();
                v
            }
            "devland_get_wsl" | "devland_get_docker" | "devland_get_android" | "devland_get_projects" | "devland_get_cleanup" | "devland_get_dev_tools" => self.ask(Req::Dev(name.trim_start_matches("devland_get_").into()))?,
            "devland_list_processes" => processes(args),
            "devland_list_services" => services(args),
            "devland_list_windows" => windows(),
            "devland_list_ports" => ports(),
            "devland_get_layout" => self.ask(Req::Layout)?,
            "tasks_get_task_image" => {
                let task = self.task_id(args)?;
                let r = self.ask(Req::TaskImage(task, arg("index").unwrap_or(0) as usize))?;
                let (Some(dir), Some(file)) = (r.get("dir").and_then(Value::as_str), r.get("name").and_then(Value::as_str)) else { return Err("imagem não encontrada".into()) };
                return tasks::read_png(std::path::Path::new(dir), file).map(Content::Png).ok_or_else(|| "imagem não encontrada no disco".into());
            }
            "tasks_add_task_image" => {
                let b64 = args.get("png_base64").and_then(Value::as_str).ok_or("falta `png_base64`")?;
                // Tarefa existe antes de gravar (sem PNG órfão).
                let task = self.task_id(args)?;
                let bytes = frog_devland_mcp::b64_decode(b64)?;
                let dir = self.ask(Req::DataDir)?;
                let dir = dir.as_str().ok_or("Task Land sem pasta")?;
                let dir = std::path::Path::new(dir);
                let file = tasks::store_png(dir, &bytes)?;
                match self.ask(Req::AppendImage(task, file.clone())) {
                    Ok(v) => v,
                    Err(e) => {
                        tasks::delete_images(dir, &[file]);
                        return Err(e);
                    }
                }
            }
            "tasks_archive_task" => {
                // A UI monta o `.md`; o disco é aqui (fora da UI); só depois de gravado a tarefa sai do quadro.
                let r = self.ask(Req::ArchiveRender(args.clone()))?;
                let field = |k: &str| r.get(k).and_then(Value::as_str).map(str::to_owned).ok_or_else(|| format!("arquivar: falta `{k}`"));
                let id = r.get("id").and_then(Value::as_u64).ok_or("arquivar: falta `id`")?;
                let a = tasks::archive::Archived { id, key: field("key")?, file: field("file")?, text: field("text")? };
                let dir = field("dir")?;
                let path = tasks::write_archive(std::path::Path::new(&dir), std::slice::from_ref(&a)).pop().ok_or("arquivar: nada gravado")??;
                // Gravou mas não saiu do quadro (mudou de coluna no meio, já arquivada): o `.md` não fica órfão.
                if let Err(e) = self.ask(Req::ArchiveApply(id)) {
                    let _ = std::fs::remove_file(&path);
                    return Err(e);
                }
                json!({ "ok": true, "id": id, "key": a.key, "file": path.to_string_lossy(), "file_wsl": frog_devland_win::launch::mnt_path(&path) })
            }
            n if tasks::mcp::owns(n) => self.ask(Req::Tasks(n.into(), args.clone()))?,
            _ => return Err(format!("ferramenta desconhecida: {name}")),
        };
        Ok(Content::Json(v))
    }
}

/// Assinatura: sobe o servidor na `port`, avisa o estado e repassa os pedidos à UI. Soltar a assinatura
/// (porta mudou, MCP desligado) derruba o servidor.
/// `key` = (porta, token): trocar qualquer um troca a assinatura (o servidor antigo cai).
pub fn events(key: &(u16, String)) -> impl iced::futures::Stream<Item = Msg> + use<> {
    let (port, token) = key.clone();
    iced::stream::channel(8, async move |mut out: iced::futures::channel::mpsc::Sender<Msg>| {
        let (tx, mut rx) = iced::futures::channel::mpsc::unbounded();
        let mut tools = devland_tools();
        tools.extend(tasks::mcp::tools());
        let server = match frog_devland_mcp::start(port, (!token.is_empty()).then_some(token), Arc::new(App { ui: tx, tools })) {
            Ok(s) => s,
            Err(e) => {
                crate::applog::write("erro", &format!("MCP: {e}"));
                let _ = out.send(Msg::McpStatus(Err(e))).await;
                return;
            }
        };
        crate::applog::write("info", &format!("MCP ouvindo em http://127.0.0.1:{port}/mcp"));
        let _ = out.send(Msg::McpStatus(Ok(port))).await;
        while let Some(p) = rx.next().await {
            if out.send(Msg::Mcp(p)).await.is_err() {
                break;
            }
        }
        drop(server);
    })
}
