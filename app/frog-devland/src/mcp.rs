//! Ferramentas MCP do app: `devland_*` (leitura do sistema; o que é caro ou vivo lê-se aqui, na thread
//! `devland-mcp`; o que a ilha Dev já tem vem da UI) e `tasks_*` (Task Land: a UI é a dona do store).
//! A ida e volta com a UI é `Msg::Mcp(Pending)` com resposta por canal (teto de 10 s).
use crate::Msg;
use frog_devland_i18n::{fmt, m};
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
}

fn obj(props: Value) -> Value {
    json!({ "type": "object", "properties": props, "additionalProperties": false })
}

fn devland_tools() -> Vec<Value> {
    let t = |name: &str, desc: &str, schema: Value| json!({ "name": name, "description": desc, "inputSchema": schema });
    vec![
        t("devland_get_system", m!("CPU, RAM, GPU, VRAM (amostra da ilha Dev, com histórico de CPU) e espaço livre no C:.", "CPU, RAM, GPU, VRAM (sample from the Dev island, with CPU history) and free space on C:."), obj(json!({}))),
        t("devland_get_wsl", m!("WSL: distro configurada, VM e distro rodando, memória, versões, disco e ferramentas da distro.", "WSL: configured distro, VM and distro running, memory, versions, disk and tools in the distro."), obj(json!({}))),
        t("devland_get_docker", m!("Containers (Docker, Podman ou nerdctl, no Windows ou no WSL): motor, estado, imagem, portas e projeto do compose.", "Containers (Docker, Podman or nerdctl, Windows or WSL): engine, state, image, ports and compose project."), obj(json!({}))),
        t("devland_get_android", m!("Android: Studio aberto, AVDs e emuladores rodando.", "Android: whether Studio is open, AVDs and running emulators."), obj(json!({}))),
        t("devland_get_projects", m!("Pastas de projetos (Windows/WSL) e a listagem aberta na aba Projetos, com branch do git.", "Project folders (Windows/WSL) and the listing open in the Projects tab, with git branches."), obj(json!({}))),
        t("devland_get_cleanup", m!("Limpeza: espaço do C:, tamanho dos caches, dos caches de pacotes, dos emuladores e a última limpeza.", "Cleanup: space on C:, size of caches, package caches and emulators, and the last cleanup."), obj(json!({}))),
        t("devland_get_dev_tools", m!("Ferramentas de desenvolvimento no PATH do Windows (versões) e variáveis de ambiente (sem o PATH).", "Development tools on the Windows PATH (versions) and environment variables (without PATH)."), obj(json!({}))),
        t(
            "devland_list_processes",
            m!("Processos agrupados por executável, com CPU (medida em ~0,6 s) e memória.", "Processes grouped by executable, with CPU (measured over ~0.6 s) and memory."),
            obj(json!({ "sort": { "type": "string", "enum": ["cpu", "memory"] }, "limit": { "type": "integer", "description": m!("padrão 25, máx. 200", "default 25, max 200") }, "name": { "type": "string", "description": m!("filtra pelo nome do .exe", "filters by .exe name") } })),
        ),
        t("devland_list_services", m!("Serviços do Windows (em execução por padrão).", "Windows services (running ones by default)."), obj(json!({ "all": { "type": "boolean", "description": m!("inclui os parados", "includes stopped ones") }, "name": { "type": "string", "description": m!("filtra por nome", "filters by name") } }))),
        t("devland_list_windows", m!("Janelas abertas na barra de tarefas e apps na bandeja.", "Windows open on the taskbar and apps in the tray."), obj(json!({}))),
        t("devland_list_ports", m!("Portas TCP em escuta e o processo dono.", "Listening TCP ports and the process that owns each."), obj(json!({}))),
        t("devland_get_layout", m!("Ilhas do Frog Devland e as células que ocupam na grade 12×8.", "Frog Devland islands and the cells they take on the 12×8 grid."), obj(json!({}))),
    ]
}

impl App {
    fn ask(&self, req: Req) -> Result<Value, String> {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        self.ui.unbounded_send(Pending { req, reply: Arc::new(Mutex::new(Some(tx))) }).map_err(|_| m!("Frog Devland encerrando", "Frog Devland is closing").to_owned())?;
        rx.recv_timeout(std::time::Duration::from_secs(10)).map_err(|_| m!("a interface não respondeu a tempo", "the interface didn't respond in time").to_owned())?
    }

    /// Id numérico do `task` dos argumentos (id ou chave `F-12`), checando que a tarefa existe.
    fn task_id(&self, args: &Value) -> Result<u64, String> {
        let task = args.get("task").ok_or(m!("falta `task`", "missing `task`"))?;
        let v = self.ask(Req::Tasks("tasks_get_task".into(), json!({ "task": task })))?;
        v.get("id").and_then(Value::as_u64).ok_or_else(|| m!("tarefa não encontrada", "task not found").into())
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
    /// Montadas a cada pedido: seguem o idioma sem reiniciar o servidor.
    fn tools(&self) -> Vec<Value> {
        let mut v = devland_tools();
        v.extend(tasks::mcp::tools());
        v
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
                let (Some(dir), Some(file)) = (r.get("dir").and_then(Value::as_str), r.get("name").and_then(Value::as_str)) else { return Err(m!("imagem não encontrada", "image not found").into()) };
                return tasks::read_png(std::path::Path::new(dir), file).map(Content::Png).ok_or_else(|| m!("imagem não encontrada no disco", "image not found on disk").into());
            }
            "tasks_add_task_image" => {
                let b64 = args.get("png_base64").and_then(Value::as_str).ok_or(m!("falta `png_base64`", "missing `png_base64`"))?;
                // Tarefa existe antes de gravar (sem PNG órfão).
                let task = self.task_id(args)?;
                let bytes = frog_devland_mcp::b64_decode(b64)?;
                let dir = self.ask(Req::DataDir)?;
                let dir = dir.as_str().ok_or(m!("Task Land sem pasta", "Task Land has no folder"))?;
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
                let job: tasks::mcp::ArchiveJob = serde_json::from_value(self.ask(Req::ArchiveRender(args.clone()))?).map_err(|e| fmt(m!("arquivar: {}", "archive: {}"), &[&e]))?;
                let (id, a) = (job.archived.id, &job.archived);
                let path = tasks::write_archive(&job.dir, std::slice::from_ref(a)).pop().ok_or(m!("arquivar: nada gravado", "archive: nothing was written"))??;
                // Gravou mas não saiu do quadro (mudou de coluna no meio, já arquivada): o `.md` não fica órfão.
                if let Err(e) = self.ask(Req::ArchiveApply(id)) {
                    let _ = std::fs::remove_file(&path);
                    return Err(e);
                }
                json!({ "ok": true, "id": id, "key": a.key.as_str(), "file": path.to_string_lossy(), "file_wsl": frog_devland_win::launch::mnt_path(&path) })
            }
            n if tasks::mcp::owns(n) => self.ask(Req::Tasks(n.into(), args.clone()))?,
            _ => return Err(fmt(m!("ferramenta desconhecida: {}", "unknown tool: {}"), &[&name])),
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
        let server = match frog_devland_mcp::start(port, (!token.is_empty()).then_some(token), Arc::new(App { ui: tx })) {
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
