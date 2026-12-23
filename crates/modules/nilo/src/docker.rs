//! Aba Docker: todos os containers (`docker ps -a`, até 30 parados), pelo motor do Windows (Docker, Podman, nerdctl) ou o Docker da
//! distro ([`Cmd`]). Um `docker events` persistente (0 CPU parado) e `docker ps` só depois de um evento
//! (agrupado em [`DEBOUNCE`]). No WSL só roda com ele ligado; o processo vivo mantém o WSL acordado (não
//! desliga por ociosidade; "segure para desligar" funciona).
use crate::actions;
use std::path::PathBuf;
use frog_devland_env::Engine;
use frog_devland_i18n::{fmt, t};
use iced::futures::{SinkExt, StreamExt};
use std::io::{BufRead, Read};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Eventos em rajada viram uma listagem só.
const DEBOUNCE: Duration = Duration::from_millis(250);
/// Espera máxima de uma rajada antes de listar.
const DEBOUNCE_MAX: Duration = Duration::from_secs(2);
/// Limite da saída do `docker ps`, de uma linha de evento e de cada campo mostrado.
const OUT_MAX: usize = 1 << 20;
const LINE_MAX: u64 = 4096;
const FIELD_MAX: usize = 128;
/// Containers parados mostrados no máximo.
const MAX_STOPPED: usize = 30;
/// Parando há mais que isso sem sumir da lista: desiste.
pub const STOP_TIMEOUT: Duration = Duration::from_secs(30);
/// Formato do `docker ps` (campos separados por `|`, que não aparece em nomes/imagens/portas).
const FORMAT: &str = "{{.ID}}|{{.Names}}|{{.Image}}|{{.State}}|{{.Status}}|{{.Ports}}|{{.Label `com.docker.compose.project`}}";
/// O do `nerdctl`, que não tem `.State` (sai do `.Status`, [`state_of`]).
const FORMAT_NERDCTL: &str = "{{.ID}}|{{.Names}}|{{.Image}}||{{.Status}}|{{.Ports}}|{{.Label `com.docker.compose.project`}}";
/// Distro onde roda o `nerdctl` do Rancher.
const RANCHER_DISTRO: &str = "rancher-desktop";

/// O `ps` do Podman 4, que não tem o `.Label` (sem o projeto do compose).
const FORMAT_NO_LABEL: &str = "{{.ID}}|{{.Names}}|{{.Image}}|{{.State}}|{{.Status}}|{{.Ports}}|";

/// Argumentos do vigia de eventos de cada motor. Puro.
fn events_args(e: Engine) -> Vec<&'static str> {
    // `destroy` no Docker = `remove` no Podman; o `nerdctl` só filtra `start`: o corte é na leitura ([`event_counts`]).
    let events: &[&str] = match e {
        Engine::Docker => &["create", "start", "die", "pause", "unpause", "rename", "destroy"],
        Engine::Podman => &["create", "start", "died", "pause", "unpause", "rename", "remove"],
        Engine::Nerdctl => return vec!["events", "--format", "{{.Namespace}} {{.Topic}} {{.Event}}"],
    };
    let mut a = vec!["events", "--filter", "type=container"];
    for ev in events {
        a.extend(["--filter", match *ev {
            "create" => "event=create",
            "start" => "event=start",
            "die" => "event=die",
            "died" => "event=died",
            "pause" => "event=pause",
            "unpause" => "event=unpause",
            "rename" => "event=rename",
            "remove" => "event=remove",
            _ => "event=destroy",
        }]);
    }
    a.extend(["--format", if e == Engine::Podman { "{{.Status}}" } else { "{{.Action}}" }]);
    a
}

/// A linha de evento muda a lista? No `nerdctl` vêm também imagens, o Kubernetes e o fim de cada `exec`
/// (healthcheck: o `id` do processo difere do `container_id`). Puro.
fn event_counts(e: Engine, line: &[u8]) -> bool {
    if e != Engine::Nerdctl {
        return true;
    }
    let t = String::from_utf8_lossy(line);
    let mut f = t.trim().splitn(3, ' ');
    let (ns, topic, event) = (f.next().unwrap_or(""), f.next().unwrap_or(""), f.next().unwrap_or(""));
    let field = |k: &str| event.split_once(k).and_then(|(_, r)| r.split('"').next());
    let own = match (field("\"container_id\":\""), field("\"id\":\"")) {
        (Some(c), Some(id)) => c == id,
        _ => true,
    };
    ns != "k8s.io" && (topic.starts_with("/containers/") || matches!(topic, "/tasks/start" | "/tasks/paused" | "/tasks/resumed") || (topic == "/tasks/exit" && own))
}

/// Estado pelo texto do `nerdctl` ("Up", "Exited (0) 2 hours ago"…). Puro.
fn state_of(status: &str) -> &'static str {
    let s = status.trim_start().to_ascii_lowercase();
    [("up", "running"), ("paused", "paused"), ("restarting", "restarting"), ("created", "created")].into_iter().find(|(p, _)| s.starts_with(p)).map_or("exited", |(_, v)| v)
}

/// Como chamar o motor de containers: o `.exe` do Windows direto ou `wsl.exe -d <distro> --exec docker`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Cmd {
    /// Programa (o `.exe` do motor ou `wsl.exe`).
    pub exe: PathBuf,
    /// Argumentos antes dos do `docker` (vazio no Windows).
    pub pre: Vec<String>,
    /// Qual CLI é.
    pub engine: Engine,
}

impl Cmd {
    /// Motor do Windows.
    pub fn windows(engine: Engine, exe: PathBuf) -> Self {
        Self { exe, pre: Vec::new(), engine }
    }

    /// Dá para chamar sem ligar nada: o `nerdctl.exe` do Rancher é um `wsl -d rancher-desktop`, que ligaria o WSL
    /// (na dúvida, com essa distro instalada, vale para qualquer `nerdctl`). Bloqueia (só nele): fora da UI.
    pub fn awake(&self) -> bool {
        let rancher = || frog_devland_env::in_rancher(&self.exe) || frog_devland_env::has_rancher_distro();
        self.engine != Engine::Nerdctl || !rancher() || actions::distro_running_checked(RANCHER_DISTRO) == Some(true)
    }

    /// `docker` dentro da distro. `None` com distro vazia ou inválida (a mesma regra do lançador).
    pub fn wsl(wsl: PathBuf, distro: &str) -> Option<Self> {
        actions::distro_ok(distro).then(|| Self { exe: wsl, pre: ["-d", distro, "--exec", "docker"].map(str::to_owned).to_vec(), engine: Engine::Docker })
    }

    /// Passa pelo WSL (só com ele pronto: `wsl -d` religaria a distro).
    pub fn is_wsl(&self) -> bool {
        !self.pre.is_empty()
    }

    /// argv completo: o prefixo e `rest`. Puro.
    pub fn argv(&self, rest: &[&str]) -> Vec<String> {
        self.pre.iter().cloned().chain(rest.iter().map(|s| (*s).to_owned())).collect()
    }
}

/// Porta de um container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    /// Porta publicada no host (`None` = só exposta).
    pub host: Option<u16>,
    /// Porta no container.
    pub inner: u16,
    /// `tcp`/`udp`.
    pub proto: String,
}

/// Ação num container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// `docker start`.
    Start,
    /// `docker restart`.
    Restart,
    /// `docker logs -f` no Windows Terminal.
    Logs,
}

/// Container ativo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Container {
    /// ID completo.
    pub id: String,
    /// Nome.
    pub name: String,
    /// Imagem.
    pub image: String,
    /// `running`, `paused`, `restarting`…
    pub state: String,
    /// "Up 3 hours (healthy)".
    pub status: String,
    /// Portas (publicadas primeiro).
    pub ports: Vec<Port>,
    /// Projeto do compose ("" = avulso).
    pub project: String,
}

impl Container {
    /// Rodando (ou pausado/reiniciando): conta como ativo.
    pub fn running(&self) -> bool {
        matches!(self.state.as_str(), "running" | "paused" | "restarting")
    }
}

/// Por que não deu para listar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `docker` não existe na distro.
    Missing,
    /// Daemon parado.
    Down,
    /// Outro erro (primeira linha da mensagem).
    Other(String),
}

/// Estado da lista.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum State {
    /// Primeira listagem em curso.
    #[default]
    Loading,
    /// Erro (sem retry por timer).
    Failed(Error),
    /// Lista (só ativos).
    Ready(Vec<Container>),
}

/// Mensagens da aba.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Resultado de um `docker ps`.
    Listed(Result<Vec<Container>, Error>),
    /// O `docker events` terminou (daemon parou).
    Ended,
    /// Tentar de novo / atualizar.
    Retry,
    /// Expandir/recolher detalhes.
    Toggle(String),
    /// Abrir `http://localhost:<porta>`.
    Port(u16),
    /// Ação num container (ID).
    Act(Action, String),
    /// Subir todos os containers parados de um projeto do compose.
    StartProject(String),
}

/// Estado da aba.
#[derive(Debug, Default)]
pub struct Docker {
    /// Lista.
    pub state: State,
    /// Geração do vigia (muda = reinicia).
    generation: u32,
    /// Containers parando (ID, desde).
    pub stopping: Vec<(String, Instant)>,
    /// Container expandido.
    pub open: Option<String>,
}

impl Docker {
    /// Containers ativos (cabeçalho da aba e bolinha do trilho).
    pub fn count(&self) -> Option<usize> {
        match &self.state {
            State::Ready(v) => Some(v.iter().filter(|c| c.running()).count()),
            _ => None,
        }
    }

    /// Algo animando (esqueleto ou parando).
    pub fn busy(&self) -> bool {
        self.state == State::Loading || !self.stopping.is_empty()
    }

    /// O WSL (re)ligou: começa carregando.
    pub fn reset(&mut self) {
        self.state = State::Loading;
        self.stopping.clear();
    }

    /// Prazo dos "Parando…".
    pub fn expire(&mut self, now: Instant) {
        self.stopping.retain(|(_, t)| now.saturating_duration_since(*t) < STOP_TIMEOUT);
    }

    /// Começou a parar `id`.
    pub fn stop(&mut self, id: String, now: Instant) {
        if !self.stopping.iter().any(|(x, _)| *x == id) {
            self.stopping.push((id, now));
        }
    }

    /// Aplica uma mensagem.
    pub fn update(&mut self, m: Msg) {
        match m {
            Msg::Listed(Ok(list)) => {
                // Parou (ou sumiu): sai do "Parando…" (a lista agora inclui os parados).
                self.stopping.retain(|(id, _)| list.iter().any(|c| &c.id == id && c.running()));
                if self.open.as_ref().is_some_and(|o| !list.iter().any(|c| &c.id == o)) {
                    self.open = None;
                }
                self.state = State::Ready(list);
            }
            Msg::Listed(Err(e)) => self.state = State::Failed(e),
            Msg::Ended => self.state = State::Failed(Error::Down),
            Msg::Retry => {
                self.state = State::Loading;
                self.generation = self.generation.wrapping_add(1);
            }
            Msg::Toggle(id) => self.open = if self.open.as_ref() == Some(&id) { None } else { Some(id) },
            Msg::Port(p) => actions::localhost(p),
            // (as ações chegam aqui só pelo `Nilo`, que confere o WSL pronto e passa a distro)
            Msg::Act(..) | Msg::StartProject(_) => {}
        }
    }

    /// Vigia (no WSL, só assine com ele pronto).
    pub fn subscription(&self, cmd: &Cmd) -> iced::Subscription<Msg> {
        iced::Subscription::run_with((cmd.clone(), self.generation), watch)
    }
}

/// Texto da saída: o `wsl.exe` escreve os próprios erros em UTF-16LE; o Linux, em UTF-8.
pub(crate) fn decode(b: &[u8]) -> String {
    let utf16 = b.len() >= 4 && b.len().is_multiple_of(2) && b.iter().skip(1).step_by(2).filter(|&&x| x == 0).count() * 2 > b.len() / 2;
    if utf16 {
        let w: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        String::from_utf16_lossy(&w)
    } else {
        String::from_utf8_lossy(b).into_owned()
    }
}

/// Classifica a mensagem de erro. Puro.
pub(crate) fn classify(msg: &str) -> Error {
    let m = msg.to_ascii_lowercase();
    // Docker Desktop fechado: o `docker.exe` não acha o pipe do motor.
    if m.contains("cannot connect to the docker daemon") || m.contains("is the docker daemon running") || m.contains("error during connect") || m.contains("//./pipe/") || m.contains("cannot connect to podman") || m.contains("containerd.sock") {
        Error::Down
    } else if m.contains("permission denied") {
        Error::Other(t!("Sem permissão no socket do Docker (adicione seu usuário ao grupo docker).", "No permission on the Docker socket (add your user to the docker group).").into())
    } else if m.contains("execvpe") || m.contains("no such file") || m.contains("not found") {
        Error::Missing
    } else {
        let first = msg.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or(t!("erro desconhecido", "unknown error"));
        Error::Other(first.chars().take(120).collect())
    }
}

/// `0.0.0.0:3000->3000/tcp, :::3000->3000/tcp, 5432/tcp` → portas únicas, publicadas primeiro. Puro.
pub fn parse_ports(s: &str) -> Vec<Port> {
    let mut out: Vec<Port> = Vec::new();
    for part in s.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (left, right) = match part.split_once("->") {
            Some((l, r)) => (Some(l), r),
            None => (None, part),
        };
        let (inner, proto) = right.split_once('/').unwrap_or((right, "tcp"));
        // Faixas ("8000-8001"): fica a primeira.
        let first = |x: &str| x.split('-').next().and_then(|v| v.parse::<u16>().ok());
        let Some(inner) = first(inner) else { continue };
        let host = left.and_then(|l| l.rsplit_once(':').map_or(Some(l), |(_, p)| Some(p))).and_then(first);
        let p = Port { host, inner, proto: proto.to_owned() };
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out.sort_by_key(|p| (p.host.is_none(), p.host.unwrap_or(p.inner)));
    out
}

/// Uma linha do `docker ps --format FORMAT`. Puro.
pub fn parse_line(line: &str) -> Option<Container> {
    let mut f = line.splitn(7, '|');
    let id = f.next()?.trim().to_owned();
    if !actions::valid_container_id(&id) {
        return None;
    }
    let cut = |s: &str| s.trim().chars().take(FIELD_MAX).collect::<String>();
    let name = cut(f.next()?);
    let image = cut(f.next()?);
    let state = cut(f.next()?);
    let status = cut(f.next()?);
    let state = if state.is_empty() { state_of(&status).to_owned() } else { state };
    let ports = parse_ports(f.next().unwrap_or(""));
    let project = cut(f.next().unwrap_or(""));
    let project = if project == "<no value>" { String::new() } else { project };
    Some(Container { id, name, image, state, status, ports, project })
}

/// Prazo do `docker ps` (WSL ou Docker travado).
const LIST_LIMIT: Duration = Duration::from_secs(30);

/// `docker ps -a`.
fn list(cmd: &Cmd) -> Result<Vec<Container>, Error> {
    if !cmd.awake() {
        return Err(Error::Down);
    }
    match list_with(cmd, if cmd.engine == Engine::Nerdctl { FORMAT_NERDCTL } else { FORMAT }) {
        Err(Error::Other(e)) if cmd.engine == Engine::Podman && e.contains("Label") => list_with(cmd, FORMAT_NO_LABEL),
        r => r,
    }
}

fn list_with(cmd: &Cmd, format: &str) -> Result<Vec<Container>, Error> {
    let argv = cmd.argv(&["ps", "-a", "--no-trunc", "--format", format]);
    let (ok, out, err) = frog_devland_win::launch::output_timeout(&cmd.exe, &argv.iter().map(String::as_str).collect::<Vec<_>>(), OUT_MAX, Some(LIST_LIMIT)).map_err(|e| {
        Error::Other(if e.kind() == std::io::ErrorKind::TimedOut { fmt(t!("o {} não respondeu a tempo", "{} didn't respond in time"), &[&cmd.engine.name()]) } else { e.to_string() })
    })?;
    if !ok {
        let msg = decode(&err);
        let msg = if msg.trim().is_empty() { decode(&out) } else { msg };
        return Err(classify(&msg));
    }
    let mut v: Vec<Container> = decode(&out).lines().filter_map(parse_line).collect();
    // Todos os rodando + no máximo `MAX_STOPPED` parados (sobras de CI/compose não incham a lista).
    let mut stopped = 0;
    v.retain(|c| c.running() || { stopped += 1; stopped <= MAX_STOPPED });
    order(&mut v);
    Ok(v)
}

/// Projetos com algo rodando primeiro, depois os parados, cada grupo em A–Z; sem projeto por último. Dentro
/// do projeto só A–Z: a linha não pula quando um container para. Puro.
fn order(v: &mut [Container]) {
    let up: std::collections::BTreeSet<String> = v.iter().filter(|c| c.running()).map(|c| c.project.clone()).collect();
    v.sort_by(|a, b| {
        let key = |c: &Container| (c.project.is_empty(), !up.contains(&c.project));
        key(a).cmp(&key(b)).then_with(|| (&a.project, &a.name).cmp(&(&b.project, &b.name)))
    });
}

/// O `docker events` e o job dele (se o app cair, o Windows fecha o job e encerra a árvore).
type Running = (std::process::Child, Option<frog_devland_win::launch::Job>);

/// Mata o `docker events` quando a assinatura cai (WSL desligou, ilha fechou, nova geração).
struct Guard {
    child: Arc<Mutex<Option<Running>>>,
    stop: Arc<std::sync::atomic::AtomicBool>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some((mut c, job)) = self.child.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() {
            // O `wsl.exe` abre outro `wsl.exe`: o job leva os dois.
            drop(job);
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// Thread `devland-docker`: lista; segue o `docker events` e relista a cada rajada.
fn watch(key: &(Cmd, u32)) -> impl iced::futures::Stream<Item = Msg> + use<> {
    let cmd = key.0.clone();
    iced::stream::channel(4, async move |mut out: iced::futures::channel::mpsc::Sender<Msg>| {
        let (tx, mut rx) = iced::futures::channel::mpsc::channel::<Msg>(4);
        let guard = Guard { child: Arc::new(Mutex::new(None)), stop: Arc::new(std::sync::atomic::AtomicBool::new(false)) };
        let (slot, stop) = (guard.child.clone(), guard.stop.clone());
        let spawned = std::thread::Builder::new().name("devland-docker".into()).stack_size(256 * 1024).spawn(move || {
            let send = |m: Msg| iced::futures::executor::block_on(tx.clone().send(m)).is_ok();
            let gone = || stop.load(std::sync::atomic::Ordering::SeqCst);
            let first = list(&cmd);
            let ok = first.is_ok();
            if !send(Msg::Listed(first)) || !ok || gone() {
                return;
            }
            // A distro do Rancher pode ter caído desde a lista.
            if !cmd.awake() {
                send(Msg::Ended);
                return;
            }
            let argv = cmd.argv(&events_args(cmd.engine));
            let engine = cmd.engine;
            let args: Vec<&str> = argv.iter().map(String::as_str).collect();
            let (mut child, job) = match frog_devland_win::launch::spawn_piped(&cmd.exe, &args) {
                Ok(c) => c,
                Err(e) => {
                    send(Msg::Listed(Err(Error::Other(e.to_string()))));
                    return;
                }
            };
            let Some(stdout) = child.stdout.take() else { return };
            {
                let mut s = slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if gone() {
                    let _ = child.kill();
                    let _ = child.wait();
                    return;
                }
                *s = Some((child, job));
            }
            // Leitor bloqueante → "sujo" (canal de 1); esta thread agrupa a rajada e relista.
            let (ltx, lrx) = std::sync::mpsc::sync_channel::<()>(1);
            let reader = std::thread::Builder::new().name("devland-docker-ev".into()).stack_size(128 * 1024).spawn(move || {
                let mut r = std::io::BufReader::new(stdout);
                let mut buf = Vec::with_capacity(64);
                loop {
                    buf.clear();
                    // Linha limitada: o excesso de uma linha enorme vira "linhas" seguintes, sem crescer.
                    match (&mut r).take(LINE_MAX).read_until(b'\n', &mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(_) if !event_counts(engine, &buf) => {}
                        Ok(_) => {
                            if let Err(std::sync::mpsc::TrySendError::Disconnected(_)) = ltx.try_send(()) {
                                break;
                            }
                        }
                    }
                }
            });
            if reader.is_err() {
                return;
            }
            let alive = || slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_mut().is_some_and(|(c, _)| matches!(c.try_wait(), Ok(None)));
            while lrx.recv().is_ok() {
                // Agrupa a rajada, mas não adia a lista mais que `DEBOUNCE_MAX` (crash-loop contínuo).
                let first = Instant::now();
                while first.elapsed() < DEBOUNCE_MAX && lrx.recv_timeout(DEBOUNCE).is_ok() {}
                // Distro (ou o Docker Desktop) caiu por fora: o `docker events` morreu; não chama `wsl -d`, que a religaria.
                if gone() || !alive() {
                    break;
                }
                if !send(Msg::Listed(list(&cmd))) {
                    return;
                }
            }
            if !gone() {
                send(Msg::Ended);
            }
        });
        if spawned.is_err() {
            return;
        }
        let _guard = guard;
        while let Some(m) = rx.next().await {
            if out.send(m).await.is_err() {
                break;
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ports() {
        let p = parse_ports("0.0.0.0:3000->3000/tcp, :::3000->3000/tcp, 5432/tcp, 127.0.0.1:8000-8001->8000-8001/udp");
        assert_eq!(p.len(), 3);
        assert_eq!(p[0], Port { host: Some(3000), inner: 3000, proto: "tcp".into() });
        assert_eq!(p[1], Port { host: Some(8000), inner: 8000, proto: "udp".into() });
        assert_eq!(p[2], Port { host: None, inner: 5432, proto: "tcp".into() });
        assert!(parse_ports("").is_empty());
    }

    #[test]
    fn lines() {
        let id = "a".repeat(64);
        let c = parse_line(&format!("{id}|api|node:20|running|Up 3 hours (healthy)|0.0.0.0:3000->3000/tcp|shop")).unwrap();
        assert_eq!((c.name.as_str(), c.project.as_str(), c.ports.len()), ("api", "shop", 1));
        let c = parse_line(&format!("{id}|db|postgres|running|Up 1 minute||<no value>")).unwrap();
        assert!(c.project.is_empty() && c.ports.is_empty());
        assert!(parse_line("lixo").is_none());
    }

    #[test]
    fn active_projects_first() {
        let c = |name: &str, state: &str, project: &str| parse_line(&format!("{}|{name}|img|{state}|x||{project}", "c".repeat(64))).unwrap();
        let mut v = vec![c("solto", "running", ""), c("a2", "exited", "alfa"), c("b2", "running", "beta"), c("b1", "exited", "beta"), c("a1", "exited", "alfa")];
        order(&mut v);
        assert_eq!(v.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["b1", "b2", "a1", "a2", "solto"]);
    }

    #[test]
    fn errors() {
        assert_eq!(classify("Cannot connect to the Docker daemon at unix:///var/run/docker.sock."), Error::Down);
        assert_eq!(classify("<3>WSL (1) ERROR: execvpe(docker) failed: No such file or directory"), Error::Missing);
        assert_eq!(classify("error during connect: open //./pipe/dockerDesktopLinuxEngine: The system cannot find the file specified."), Error::Down, "Docker Desktop fechado");
        assert_eq!(Cmd::wsl(PathBuf::from("wsl.exe"), ""), None, "sem distro, nada de `wsl -d \"\"`");
        assert_eq!(Cmd::wsl(PathBuf::from("wsl.exe"), "-x"), None);
        let w = Cmd::wsl(PathBuf::from(r"C:\Windows\System32\wsl.exe"), "Ubuntu").unwrap();
        assert_eq!(w.argv(&["ps", "-a"]), ["-d", "Ubuntu", "--exec", "docker", "ps", "-a"]);
        let d = Cmd::windows(Engine::Docker, PathBuf::from(r"C:\Docker\docker.exe"));
        assert!(w.is_wsl() && !d.is_wsl());
        assert_eq!(d.argv(&["ps", "-a"]), ["ps", "-a"]);
        assert!(matches!(classify("permission denied while trying to connect"), Error::Other(_)));
        let w: Vec<u8> = "erro".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(decode(&w), "erro");
        assert_eq!(decode(b"ok\n"), "ok\n");
    }

    #[test]
    fn engines() {
        // Podman com a máquina parada e nerdctl sem o containerd: parado, não "erro".
        assert_eq!(classify("Cannot connect to Podman. Please verify your connection to the Linux system using `podman system connection list`"), Error::Down);
        assert_eq!(classify("level=fatal msg=\"cannot access containerd socket \\\"/run/k3s/containerd/containerd.sock\\\": no such file or directory\""), Error::Down);
        let id = "d".repeat(64);
        let state = |s: &str| parse_line(&format!("{id}|web|nginx||{s}|0.0.0.0:80->80/tcp|shop")).unwrap().state;
        assert_eq!(["Up", "Exited (0) 2 hours ago", "Created", "Paused", "Restarting (1) 3 seconds ago"].map(state), ["running", "exited", "created", "paused", "restarting"]);
        assert!(events_args(Engine::Podman).contains(&"event=died") && events_args(Engine::Docker).contains(&"event=die"));
        assert!(!events_args(Engine::Nerdctl).contains(&"--filter"));
        let n = |l: &str| event_counts(Engine::Nerdctl, l.as_bytes());
        assert!(n("default /containers/create {\"id\":\"a\"}\n") && n("default /tasks/exit {\"container_id\":\"a\",\"id\":\"a\",\"pid\":1}\n"));
        assert!(!n("default /tasks/exit {\"container_id\":\"a\",\"id\":\"exec-1\"}\n"), "fim de um healthcheck");
        assert!(!n("default /tasks/exec-started {}\n") && !n("k8s.io /tasks/start {}\n") && !n("\n"));
        assert!(event_counts(Engine::Docker, b"start\n"));
        // Só o nerdctl do Rancher passa pelo WSL.
        assert!(Cmd::windows(Engine::Podman, PathBuf::from(r"C:\p\podman.exe")).awake());
    }

    #[test]
    fn retry_and_stop() {
        let mut d = Docker::default();
        let id = "b".repeat(64);
        let c = parse_line(&format!("{id}|x|img|running|Up|| ")).unwrap();
        d.update(Msg::Listed(Ok(vec![c])));
        assert_eq!(d.count(), Some(1));
        let t = Instant::now();
        d.stop(id.clone(), t);
        d.update(Msg::Listed(Ok(vec![])));
        assert!(d.stopping.is_empty(), "sumiu da lista: parou");
        d.update(Msg::Retry);
        assert_eq!(d.state, State::Loading);
        d.stop(id, t);
        d.expire(t + STOP_TIMEOUT);
        assert!(d.stopping.is_empty(), "prazo");
    }
}
