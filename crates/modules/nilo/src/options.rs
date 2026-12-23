//! Aba Opções (⚙ no trilho). Sem campos de texto (a ilha não recebe foco de teclado):
//! alternâncias, segmentados, listas lidas do sistema (distros do WSL, perfis do Windows Terminal) e o
//! seletor de pastas do Windows. Cada mudança é gravada na hora em `config.toml`/`theme.toml`
//! (`frog_devland_config::edit`, comentários preservados); o hot-reload aplica.
use crate::actions;
use frog_devland_config::edit::Change;
use frog_devland_i18n::{fmt, t};
use iced::Task;
use std::path::PathBuf;

/// O que a aba precisa saber da config do app (fora do `[dev]`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ctx {
    /// Pasta da config.
    pub dir: PathBuf,
    /// `[[island]]` da Dev: id e monitor (`primary`/`secondary`/`all`).
    pub island: Option<(String, &'static str)>,
    /// Todas as ilhas (mapa da grade).
    pub islands: Vec<frog_devland_config::Island>,
    /// Servidor MCP: `None` = desligado; porta ouvindo ou o erro.
    pub mcp: Option<Result<u16, String>>,
    /// `[mcp] token` (vazio = sem token): vai no registro dos agentes.
    pub token: String,
    /// `[agents] codex` (vazio = detectar).
    pub codex: String,
    /// `theme.toml`: `mode` e `backdrop`.
    pub mode: &'static str,
    /// Ver [`Ctx::mode`].
    pub backdrop: &'static str,
    /// `theme.toml`: `renderer` (`cpu`/`gpu`; vale ao reiniciar).
    pub renderer: &'static str,
}

/// Qual pasta escolher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folder {
    /// `nilo.projects`.
    Windows,
    /// `nilo.projects_wsl` (escolhida em `\\wsl.localhost\<distro>\…`).
    Wsl,
}

/// Exe de cada agente, por `Kind as usize`.
pub type Found = [Option<PathBuf>; agents::COUNT];

/// Mensagens da aba.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Leitura do sistema: iniciar com o Windows, perfis do Windows Terminal, agentes e em quais o MCP já está.
    Loaded(bool, Vec<String>, Box<Found>, [bool; agents::COUNT]),
    /// Agentes procurados de novo (o caminho na config mudou).
    AgentsFound(Box<Found>),
    /// Liga/desliga iniciar com o Windows.
    Autostart(bool),
    /// Resultado de gravar o registro.
    AutostartSet(Result<bool, String>),
    /// Mudar a config.
    Set(Change),
    /// Resultado de gravar a config.
    Saved(Result<(), String>),
    /// Abrir o seletor de pasta.
    Pick(Folder),
    /// Pasta escolhida (`None` = cancelou).
    Picked(Folder, Option<PathBuf>),
    /// Abrir `config.toml` no Bloco de Notas.
    OpenConfig,
    /// Registrar o MCP no agente (exe, porta).
    RegisterMcp(agents::Kind, PathBuf, u16),
    /// Resultado do registro.
    McpRegistered(agents::Kind, Result<(), String>),
    /// Copiar a URL do MCP.
    CopyMcp(u16),
}

/// Estado da aba.
#[derive(Debug, Default)]
pub struct Options {
    /// Contexto atual (vem da config).
    pub ctx: Ctx,
    /// Lido do sistema (`None` = lendo).
    pub autostart: Option<bool>,
    /// Distros do WSL do usuário (do ambiente detectado; sem as dos motores de container).
    pub distros: Vec<String>,
    /// Perfis do Windows Terminal.
    pub profiles: Vec<String>,
    /// Lendo o sistema (registro, perfis, agentes).
    pub(crate) loading: bool,
    /// Caminhos da config dos agentes (`dev.claude`, `agents.codex`) da última busca.
    agents_cfg: (String, String),
    /// Gravando.
    pub saving: bool,
    /// Último erro (gravar config/registro).
    pub error: Option<String>,
    /// Agentes encontrados (lidos com o resto ao abrir a aba; `None` também enquanto lê).
    pub found: Found,
    /// Registro do MCP em curso (qual agente).
    pub registering: Option<agents::Kind>,
    /// Último resultado do registro, por agente (`Kind as usize`).
    pub registered: [Option<Result<(), String>>; agents::COUNT],
}

/// Perfis (`name`) de `settings.json` do Windows Terminal (estável ou Preview), visíveis. Puro na leitura.
pub fn wt_profiles(json: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&strip_jsonc(json)) else { return Vec::new() };
    let list = v.get("profiles").and_then(|p| p.get("list").or(Some(p))).and_then(|l| l.as_array()).cloned().unwrap_or_default();
    list.iter()
        .filter(|p| !p.get("hidden").and_then(serde_json::Value::as_bool).unwrap_or(false))
        .filter_map(|p| p.get("name").and_then(|n| n.as_str()).map(str::to_owned))
        .filter(|n| !n.is_empty() && n.len() <= 64 && !n.contains(';'))
        .take(32)
        .collect()
}

/// Tira comentários `//` e `/* */` (fora de strings) e vírgulas finais: o `settings.json` do WT é JSONC. Puro.
fn strip_jsonc(s: &str) -> String {
    let (mut out, mut it) = (String::with_capacity(s.len()), s.chars().peekable());
    let mut in_str = false;
    while let Some(c) = it.next() {
        if in_str {
            out.push(c);
            if c == '\\' {
                if let Some(n) = it.next() {
                    out.push(n);
                }
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
            out.push(c);
        } else if c == '/' && it.peek() == Some(&'/') {
            for n in it.by_ref() {
                if n == '\n' {
                    out.push('\n');
                    break;
                }
            }
        } else if c == '/' && it.peek() == Some(&'*') {
            it.next();
            let mut prev = ' ';
            for n in it.by_ref() {
                if prev == '*' && n == '/' {
                    break;
                }
                prev = n;
            }
        } else {
            out.push(c);
        }
    }
    // Vírgula antes de `]`/`}`.
    let re_trailing = |t: &str| {
        let mut r = String::with_capacity(t.len());
        let chars: Vec<char> = t.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == ',' {
                let mut j = i + 1;
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                if j < chars.len() && (chars[j] == ']' || chars[j] == '}') {
                    i += 1;
                    continue;
                }
            }
            r.push(chars[i]);
            i += 1;
        }
        r
    };
    re_trailing(&out)
}

fn read_profiles() -> Vec<String> {
    let Some(local) = frog_devland_win::system::local_app_data() else { return Vec::new() };
    for pkg in ["Microsoft.WindowsTerminal_8wekyb3d8bbwe", "Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe"] {
        let p = local.join("Packages").join(pkg).join(r"LocalState\settings.json");
        // No máximo 1 MiB lido do disco.
        let read = std::fs::File::open(&p).and_then(|f| {
            use std::io::Read;
            let mut s = String::new();
            f.take(1 << 20).read_to_string(&mut s).map(|_| s)
        });
        if let Ok(s) = read {
            let v = wt_profiles(&s);
            if !v.is_empty() {
                return v;
            }
        }
    }
    Vec::new()
}

/// URL do servidor MCP local.
pub fn mcp_url(port: u16) -> String {
    format!("http://127.0.0.1:{port}/mcp")
}

/// Registra o MCP no agente (`mcp remove` + `mcp add`, com o token se houver; ADR 0007). O nome é o da
/// instância: a de teste nunca troca o registro da padrão. Bloqueia.
fn register_mcp(kind: agents::Kind, exe: &std::path::Path, port: u16, token: &str) -> Result<(), String> {
    let home = frog_devland_win::system::user_profile().ok_or(t!("pasta do usuário", "user folder"))?;
    let token = (!token.is_empty()).then_some(token);
    agents::register_mcp(kind, exe, home, frog_devland_win::app::app_name(), &mcp_url(port), token)
        .map_err(|e| e.lines().find(|l| !l.trim().is_empty()).unwrap_or(t!("falhou", "failed")).chars().take(120).collect())
}

/// Procura os agentes; só o Claude Code e o Codex têm caminho na config.
fn find_agents(claude: &str, codex: &str) -> Box<Found> {
    Box::new(agents::Kind::ALL.map(|k| {
        actions::agent_exe(k, match k {
            agents::Kind::Claude => claude,
            agents::Kind::Codex => codex,
            _ => "",
        })
    }))
}

/// Em quais agentes o MCP desta instância já está (lê os arquivos deles). Bloqueia.
fn registered() -> [bool; agents::COUNT] {
    let home = frog_devland_win::system::user_profile();
    agents::Kind::ALL.map(|k| home.is_some_and(|h| agents::is_registered(k, h, frog_devland_win::app::app_name())))
}

fn load(claude: &str, codex: &str) -> Msg {
    Msg::Loaded(frog_devland_win::registry::autostart_enabled(), read_profiles(), find_agents(claude, codex), registered())
}

/// Caminho Linux de uma pasta escolhida em `\\wsl.localhost\<distro>\…` (ou `\\wsl$\…`). Puro.
pub fn linux_path(p: &std::path::Path, distro: &str) -> Option<String> {
    // A distro inteira (`Ubuntu` não casa com `Ubuntu-22.04`).
    let (d, lin) = frog_devland_config::split_wsl_unc(&p.to_string_lossy())?;
    (!distro.is_empty() && d.eq_ignore_ascii_case(distro)).then_some(lin)
}

impl Options {
    /// Config nova: guarda o contexto.
    pub fn set_ctx(&mut self, ctx: Ctx) {
        self.ctx = ctx;
    }

    /// Lê o sistema ao abrir a aba. `claude` = `dev.claude` (vazio = detectar); o `codex` vem do contexto.
    pub fn ensure(&mut self, claude: &str) -> Task<Msg> {
        // Uma leitura por sessão (registro, settings.json do WT, agentes); não a cada visita.
        if self.loading || self.autostart.is_some() {
            return Task::none();
        }
        self.loading = true;
        self.agents_cfg = (claude.to_owned(), self.ctx.codex.clone());
        let (a, b) = self.agents_cfg.clone();
        actions::bg(move || load(&a, &b))
    }

    /// Config nova: se o caminho de um agente mudou e a aba já leu, procura os agentes de novo.
    pub fn configure(&mut self, claude: &str) -> Task<Msg> {
        let now = (claude.to_owned(), self.ctx.codex.clone());
        if self.agents_cfg == now {
            return Task::none();
        }
        self.agents_cfg = now;
        if self.autostart.is_none() {
            return Task::none();
        }
        let (a, b) = self.agents_cfg.clone();
        actions::bg(move || Msg::AgentsFound(find_agents(&a, &b)))
    }

    fn save(&mut self, c: Change) -> Task<Msg> {
        self.saving = true;
        self.error = None;
        let dir = self.ctx.dir.clone();
        actions::bg(move || Msg::Saved(frog_devland_config::edit::apply(&dir, &c)))
    }

    /// Aplica uma mensagem (`cfg` = o `[dev]` como está no arquivo; `distro` = a efetiva).
    pub fn update(&mut self, m: Msg, cfg: &frog_devland_config::Nilo, distro: &str, wsl_ready: bool) -> Task<Msg> {
        match m {
            Msg::AgentsFound(f) => self.found = *f,
            Msg::Loaded(a, p, f, mcp) => {
                for (r, _) in self.registered.iter_mut().zip(mcp).filter(|(r, on)| *on && r.is_none()) {
                    *r = Some(Ok(()));
                }
                self.loading = false;
                self.found = *f;
                self.autostart = Some(a);
                self.profiles = p;
            }
            Msg::Autostart(on) => {
                self.autostart = Some(on);
                return actions::bg(move || Msg::AutostartSet(frog_devland_win::registry::set_autostart(on).map(|()| on).map_err(|e| e.message())));
            }
            Msg::AutostartSet(Ok(on)) => self.autostart = Some(on),
            Msg::AutostartSet(Err(e)) => {
                self.error = Some(fmt(t!("Iniciar com o Windows: {}", "Start with Windows: {}"), &[&e]));
                self.autostart = Some(frog_devland_win::registry::autostart_enabled());
            }
            Msg::Set(c) => return self.save(c),
            Msg::Saved(r) => {
                self.saving = false;
                self.error = r.err();
            }
            Msg::Pick(f) => {
                if f == Folder::Wsl && !wsl_ready {
                    return Task::none();
                }
                let start = match f {
                    // Só pasta local (uma em `\\wsl.localhost` ligaria o WSL ao abrir o seletor).
                    Folder::Windows => Some(PathBuf::from(&cfg.projects)).filter(|p| frog_devland_env::local_path(p)),
                    // Sem pasta inicial no WSL: tocar `\\wsl.localhost` depois de o WSL cair o religaria.
                    Folder::Wsl => None,
                };
                return actions::bg(move || {
                    let _com = frog_devland_win::launch::com_sta();
                    let title = if f == Folder::Windows { t!("Pasta de projetos (Windows)", "Projects folder (Windows)") } else { t!("Pasta de projetos (WSL)", "Projects folder (WSL)") };
                    Msg::Picked(f, frog_devland_win::tools::pick_folder(title, start.as_deref()))
                });
            }
            Msg::Picked(_, None) => {}
            Msg::Picked(Folder::Windows, Some(p)) => return self.save(Change::NiloText("projects", p.to_string_lossy().into_owned())),
            Msg::Picked(Folder::Wsl, Some(p)) => match linux_path(&p, distro) {
                Some(lin) => return self.save(Change::NiloText("projects_wsl", lin)),
                None => self.error = Some(fmt(t!("Escolha uma pasta dentro de \\\\wsl.localhost\\{}", "Choose a folder inside \\\\wsl.localhost\\{}"), &[&distro])),
            },
            Msg::RegisterMcp(kind, exe, port) => {
                if self.registering.is_some() {
                    return Task::none();
                }
                self.registering = Some(kind);
                self.registered[kind as usize] = None;
                let token = self.ctx.token.clone();
                return actions::bg(move || Msg::McpRegistered(kind, register_mcp(kind, &exe, port, &token)));
            }
            Msg::McpRegistered(kind, r) => {
                self.registering = None;
                self.registered[kind as usize] = Some(r);
            }
            Msg::CopyMcp(port) => return iced::clipboard::write(mcp_url(port)),
            Msg::OpenConfig => {
                if let Some(w) = frog_devland_win::system::windows_dir() {
                    actions::exe(w.join(r"System32\notepad.exe"), vec![self.ctx.dir.join("config.toml").to_string_lossy().into_owned()], "Bloco de Notas");
                }
            }
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_from_wt_settings() {
        let j = r#"{"profiles":{"list":[{"name":"Ubuntu"},{"name":"Oculto","hidden":true},{"name":"MSYS / MSYS2"},{"name":"a;b"}]}}"#;
        assert_eq!(wt_profiles(j), vec!["Ubuntu".to_owned(), "MSYS / MSYS2".to_owned()]);
        assert!(wt_profiles("lixo").is_empty());
    }

    #[test]
    fn wsl_paths() {
        let p = std::path::Path::new(r"\\wsl.localhost\Ubuntu\home\eu\proj");
        assert_eq!(linux_path(p, "Ubuntu").as_deref(), Some("/home/eu/proj"));
        assert_eq!(linux_path(std::path::Path::new(r"\\wsl$\Ubuntu"), "Ubuntu").as_deref(), Some("/"));
        assert_eq!(linux_path(std::path::Path::new(r"C:\x"), "Ubuntu"), None);
        assert_eq!(linux_path(std::path::Path::new(r"\\wsl.localhost\Ubuntu-22.04\x"), "Ubuntu"), None, "a distro inteira");
        assert_eq!(linux_path(p, ""), None);
    }
}
