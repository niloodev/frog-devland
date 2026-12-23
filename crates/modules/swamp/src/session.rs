//! A sessão do Claude Code do Wooglet: um `claude -p` em stream-json, com cwd no lar e sem janela. Duas
//! threads: `devland-swamp-out` lê o stdout (uma linha = um evento) e `devland-swamp-in` escreve no stdin
//! (a UI nunca faz I/O). O processo fica num job próprio: soltar a sessão encerra a árvore (ADR 0004).
//! A config do app (settings, MCP, persona) vem de fora do lar, para o modelo não poder editá-la.

use crate::proto::{self, Event};
use frog_devland_win::launch::Job;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::Child;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

/// Linha maior que isto é descartada (uma resposta inteira cabe com folga).
const MAX_LINE: usize = 16 * 1024 * 1024;

/// Variáveis que desviariam a cobrança ou o tráfego, ou vazariam de um Claude Code pai.
const REMOVE_ENV: [&str; 5] = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_BASE_URL", "CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"];

/// O "cérebro" do Wooglet: o agente que roda por trás dele. Na v1.0, só o Claude Code (o modelo de segurança
/// da ilha depende da aprovação pelo stdio, do `deny` por `--settings` e dos hooks de memória dele); outro
/// agente entra aqui com os seus argumentos, ambiente e leitor do stream, virando os mesmos `proto::Event`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Brain {
    /// Claude Code (`claude -p` em stream-json).
    #[default]
    Claude,
}

impl Brain {
    /// O cérebro da config (`[agents] wooglet`); desconhecido = Claude.
    pub fn from_config(_v: &str) -> Self {
        Brain::Claude
    }

    /// Argumentos do processo.
    pub fn args(self, spec: &Spec) -> Vec<String> {
        match self {
            Brain::Claude => args(spec),
        }
    }

    /// Variáveis que saem do ambiente do filho.
    pub fn remove_env(self) -> &'static [&'static str] {
        match self {
            Brain::Claude => &REMOVE_ENV,
        }
    }

    /// Uma linha do stdout → evento.
    pub fn parse(self, line: &str) -> Event {
        match self {
            Brain::Claude => proto::parse(line),
        }
    }
}

/// Como abrir a sessão.
#[derive(Debug, Clone)]
pub struct Spec {
    /// Quem roda por trás do Wooglet.
    pub brain: Brain,
    /// O `claude.exe` (resolvido no `configure`).
    pub claude: PathBuf,
    /// O lar (cwd): memória, skills e `CLAUDE.md`.
    pub lar: PathBuf,
    /// A config do app, fora do lar (`%LOCALAPPDATA%\<app>\swamp`): `settings.json`,
    /// `persona.md` e, com o MCP ligado, `mcp.json`.
    pub app: PathBuf,
    /// Há `mcp.json` (MCP do Devland ligado).
    pub mcp: bool,
    /// Continuar uma sessão (o dia de hoje) em vez de abrir outra.
    pub resume: Option<String>,
    /// `default`, `acceptEdits`, `plan` ou `auto` (sempre explícito: não herda o `defaultMode` do usuário).
    pub mode: String,
}

/// Argumentos do `claude` (puro, para teste).
pub fn args(spec: &Spec) -> Vec<String> {
    let mut a: Vec<String> = ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--include-partial-messages", "--permission-prompt-tool", "stdio"].map(String::from).to_vec();
    let file = |n: &str| spec.app.join(n).display().to_string();
    a.extend(["--append-system-prompt-file".into(), file("persona.md"), "--settings".into(), file("settings.json"), "--permission-mode".into(), spec.mode.clone()]);
    if spec.mcp {
        a.extend(["--mcp-config".into(), file("mcp.json")]);
    }
    if let Some(id) = &spec.resume {
        a.extend(["--resume".into(), id.clone()]);
    }
    a
}

/// O que sai da sessão para a UI.
#[derive(Debug, Clone)]
pub enum Out {
    /// Uma linha do stream.
    Event(Event),
    /// O processo terminou (código de saída, se houver).
    Exited(Option<i32>),
}

/// Uma sessão viva. Ao soltar, a árvore inteira é encerrada (o job fecha).
pub struct Session {
    input: Sender<String>,
    child: Arc<Mutex<Child>>,
    job: Option<Job>,
}

impl Session {
    /// Sobe o processo e as duas threads. `on` é chamado na thread de leitura (mande para a UI por canal).
    /// Devolve também se o processo entrou no job (fora dele: só o `claude.exe` morre no `kill`).
    pub fn start(spec: &Spec, on: impl Fn(Out) + Send + 'static) -> std::io::Result<(Session, bool)> {
        let args = spec.brain.args(spec);
        let argv: Vec<&str> = args.iter().map(String::as_str).collect();
        let (mut child, job) = frog_devland_win::launch::spawn_duplex(&spec.claude, &argv, &spec.lar, spec.brain.remove_env(), &[])?;
        let stdout = child.stdout.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
        let mut stdin = child.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
        let child = Arc::new(Mutex::new(child));
        let (tx, rx) = channel::<String>();
        std::thread::Builder::new().name("devland-swamp-in".into()).stack_size(64 * 1024).spawn(move || {
            for line in rx {
                if stdin.write_all(line.as_bytes()).and_then(|_| stdin.write_all(b"\n")).and_then(|_| stdin.flush()).is_err() {
                    break;
                }
            }
        })?;
        let waiter = Arc::clone(&child);
        let brain = spec.brain;
        std::thread::Builder::new().name("devland-swamp-out".into()).stack_size(256 * 1024).spawn(move || {
            let mut r = BufReader::new(stdout);
            let mut buf = Vec::new();
            loop {
                buf.clear();
                match r.by_ref().take(MAX_LINE as u64 + 1).read_until(b'\n', &mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) if n > MAX_LINE => {
                        // Linha gigante: descarta até o fim dela, sem guardar (pedaço a pedaço do buffer).
                        while let Ok(chunk) = r.fill_buf() {
                            if chunk.is_empty() {
                                break;
                            }
                            let (used, end) = match chunk.iter().position(|&b| b == b'\n') {
                                Some(p) => (p + 1, true),
                                None => (chunk.len(), false),
                            };
                            r.consume(used);
                            if end {
                                break;
                            }
                        }
                    }
                    Ok(_) => {
                        let line = String::from_utf8_lossy(&buf);
                        let line = line.trim_end();
                        if !line.is_empty() {
                            on(Out::Event(brain.parse(line)));
                        }
                    }
                }
                // Uma linha enorme (print em base64) não deixa 16 MiB presos pela sessão toda.
                if buf.capacity() > 1 << 20 {
                    buf = Vec::with_capacity(64 << 10);
                }
            }
            let code = waiter.lock().ok().and_then(|mut c| c.wait().ok()).and_then(|s| s.code());
            on(Out::Exited(code));
        })?;
        let in_job = job.is_some();
        Ok((Session { input: tx, child, job }, in_job))
    }

    /// Manda uma linha (já em JSON) para o stdin. `false` se a sessão acabou.
    pub fn send(&self, line: String) -> bool {
        self.input.send(line).is_ok()
    }

    /// Encerra a árvore (claude, comandos longos, servidores MCP). O fim chega como `Out::Exited`.
    pub fn kill(&self) {
        match &self.job {
            Some(j) => j.terminate(),
            // Sem job: só o claude (a leitura pode estar em `wait()` com o lock; aí ele já está saindo).
            None => {
                if let Ok(mut c) = self.child.try_lock() {
                    let _ = c.kill();
                }
            }
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argumentos() {
        let spec = Spec { brain: Brain::Claude, claude: PathBuf::from(r"C:\c\claude.exe"), lar: PathBuf::from(r"C:\Users\x\swamp"), app: PathBuf::from(r"C:\L\swamp"), mcp: true, resume: Some("abc".into()), mode: "plan".into() };
        let a = args(&spec);
        assert_eq!(&a[..2], ["-p", "--input-format"]);
        assert!(a.windows(2).any(|w| w == ["--permission-prompt-tool", "stdio"]));
        assert!(a.windows(2).any(|w| w[0] == "--append-system-prompt-file" && w[1] == r"C:\L\swamp\persona.md"));
        assert!(a.windows(2).any(|w| w[0] == "--settings" && w[1] == r"C:\L\swamp\settings.json"));
        assert!(a.windows(2).any(|w| w[0] == "--mcp-config" && w[1].ends_with("mcp.json")));
        assert!(a.windows(2).any(|w| w == ["--resume", "abc"]));
        assert!(a.windows(2).any(|w| w == ["--permission-mode", "plan"]));
        assert!(!a.iter().any(|x| x.contains("dangerously") || x.contains("bypass")));
        let sem_mcp = Spec { mcp: false, resume: None, ..spec };
        assert!(!args(&sem_mcp).iter().any(|x| x == "--mcp-config" || x == "--resume"));
    }
}
