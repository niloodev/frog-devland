//! O rascunho do assistente (o que a pessoa escolheu) e o que o "Aplicar" e a "Manutenção" fazem (bloqueiam:
//! rodam fora da UI). Puro onde dá: `layout`, `folder_value`, `Draft::plan`.
use crate::{Line, Maint, Mode, SETUP_VERSION, Side, TAREFAS};
use agents::Kind;
use frog_devland_config::Config;
use frog_devland_config::edit::{Change, IslandSpec, SetupPlan};
use frog_devland_env::Env;
use frog_devland_i18n::{fmt, t};
use std::path::Path;

/// Idiomas: (valor na config, rótulo).
pub(crate) const LANGS: [(&str, &str); 3] = [("auto", "auto"), ("pt-BR", "Português"), ("en", "English")];
/// Docker: (valor, rótulo pt, rótulo en).
pub(crate) const DOCKER: [(&str, &str, &str); 4] = [("auto", "Automático", "Automatic"), ("windows", "Windows", "Windows"), ("wsl", "WSL", "WSL"), ("off", "Sem Docker", "No Docker")];
/// Terminal: (valor, rótulo pt, rótulo en).
pub(crate) const TERMINAL: [(&str, &str, &str); 3] = [("auto", "Automático", "Automatic"), ("wt", "Windows Terminal", "Windows Terminal"), ("console", "Console", "Console")];
/// Ilhas: (id e módulo no arquivo).
pub(crate) const ISLANDS: [&str; 4] = ["dev", "tasks", "agents", "swamp"];
/// Monitores: (valor, rótulo pt, rótulo en).
pub(crate) const MONITORS: [(&str, &str, &str); 3] = [("primary", "Principal", "Main"), ("secondary", "Secundário", "Secondary"), ("all", "Todos", "All")];

/// O que a pessoa escolheu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    /// `auto` | `pt-BR` | `en`.
    pub language: &'static str,
    /// Usar o WSL.
    pub wsl: bool,
    /// Distro (vazio = a padrão do WSL).
    pub distro: String,
    /// Docker (`plan::DOCKER`).
    pub docker: &'static str,
    /// Terminal (`plan::TERMINAL`).
    pub terminal: &'static str,
    /// Pasta de projetos no Windows.
    pub projects: String,
    /// Pasta de projetos no WSL (caminho Linux).
    pub projects_wsl: String,
    /// Registrar o MCP, por agente (`Kind as usize`).
    pub mcp: [bool; 2],
    /// Instalar `/tarefas`, por agente.
    pub skill: [bool; 2],
    /// Exigir token no MCP.
    pub token: bool,
    /// Ilhas ligadas (`ISLANDS`).
    pub islands: [bool; 4],
    /// Monitor das ilhas.
    pub monitor: &'static str,
    /// Avisar quando sair versão nova.
    pub updates: bool,
    /// Ligar a nossa status line no Claude Code (limites na ilha dos agentes).
    pub statusline: bool,
}

fn known(v: &str, list: &[&'static str]) -> &'static str {
    list.iter().copied().find(|x| *x == v).unwrap_or(list[0])
}

impl Draft {
    /// Da config atual. 1ª execução: token ligado e as ilhas do padrão (Dev + Task Land).
    pub fn from_config(cfg: &Config, mode: Mode) -> Self {
        let n = &cfg.nilo;
        let has = |m: &str| cfg.islands.iter().any(|i| i.visible && i.module == frog_devland_config::module_id(m));
        let monitor = cfg.islands.iter().find(|i| i.visible).map_or("primary", |i| i.monitor.key());
        Self {
            language: known(&cfg.language, &["auto", "pt-BR", "en"]),
            wsl: n.wsl != "off",
            distro: n.distro.clone(),
            docker: known(&n.docker, &["auto", "windows", "wsl", "off"]),
            terminal: known(&n.terminal, &["auto", "wt", "console"]),
            projects: n.projects.clone(),
            projects_wsl: n.projects_wsl.clone(),
            mcp: [true; 2],
            skill: [true; 2],
            token: mode == Mode::First || !cfg.mcp.token.is_empty(),
            islands: ISLANDS.map(has),
            monitor: known(monitor, &["primary", "secondary", "all"]),
            updates: cfg.updates,
            statusline: false,
        }
    }

    /// Ajusta ao que foi detectado: sem WSL, desliga; distro inexistente vira a padrão; agente ausente não
    /// é marcado. Na 1ª execução, liga a ilha dos agentes se houver algum.
    pub fn fill_from_env(&mut self, env: &Env, mode: Mode) {
        if !env.has_wsl() {
            self.wsl = false;
        }
        if !env.distros.iter().any(|d| d.name.eq_ignore_ascii_case(&self.distro)) {
            self.distro = env.default_distro().unwrap_or_default().to_owned();
        }
        let found = [env.claude.is_some(), env.codex.is_some()];
        self.statusline &= found[0];
        for (i, f) in found.iter().enumerate() {
            self.mcp[i] &= f;
            self.skill[i] &= f;
        }
        if mode == Mode::First && (found[0] || found[1]) {
            self.islands[2] = true;
        }
    }

    /// O plano para a config. `orig` = ilhas ao abrir (o layout só é refeito se o conjunto mudou ou na 1ª
    /// execução); `token` = o token novo (se for ligar agora).
    pub fn plan(&self, mode: Mode, orig: [bool; 4], token: Option<String>) -> SetupPlan {
        let s = |v: &str| v.to_owned();
        let mut dev = vec![
            (s("wsl"), s(if self.wsl { "auto" } else { "off" })),
            (s("docker"), s(self.docker)),
            (s("terminal"), s(self.terminal)),
            (s("projects"), self.projects.clone()),
            (s("projects_wsl"), self.projects_wsl.clone()),
        ];
        if !self.distro.is_empty() {
            dev.push((s("distro"), self.distro.clone()));
            dev.push((s("terminal_profile"), self.distro.clone()));
        }
        let islands = (mode == Mode::First || orig != self.islands).then(|| layout(self.islands, self.monitor));
        SetupPlan { language: Some(s(self.language)), dev, islands, mcp_token: token, setup: Some(SETUP_VERSION), updates: Some(self.updates) }
    }
}

/// Áreas na grade 12×8 para as ilhas ligadas: Dev nas 3 colunas da direita; Task Land no resto à
/// esquerda; agentes e Swamp numa coluna de 4 entre as duas (empilhadas se as duas). Puro.
pub fn layout(on: [bool; 4], monitor: &str) -> Vec<IslandSpec> {
    let [dev, tasks, agents, swamp] = on;
    let width: u8 = if dev { 9 } else { 12 };
    let mut out = Vec::new();
    let mut push = |i: usize, area: [u8; 4]| out.push(IslandSpec { id: ISLANDS[i].into(), module: ISLANDS[i].into(), area, monitor: monitor.into() });
    let side = u8::from(agents) + u8::from(swamp);
    let col = if tasks && side > 0 { 4 } else if tasks { 0 } else { width };
    if tasks {
        push(1, [0, 0, width - col, 8]);
    }
    let x = width - col;
    match (agents, swamp, tasks) {
        (true, true, true) => {
            push(2, [x, 0, col, 4]);
            push(3, [x, 4, col, 4]);
        }
        (true, true, false) => {
            push(2, [0, 0, width / 2, 8]);
            push(3, [width / 2, 0, width - width / 2, 8]);
        }
        (true, false, _) => push(2, [x, 0, col, 8]),
        (false, true, _) => push(3, [x, 0, col, 8]),
        _ => {}
    }
    if dev {
        push(0, [9, 0, 3, 8]);
    }
    out
}

/// Pasta escolhida no seletor → valor da config: no Windows, o caminho; no WSL, o caminho Linux dentro de
/// `\\wsl.localhost\<distro>\…` (ou `\\wsl$`). `None` se não for da distro. Puro.
pub(crate) fn folder_value(side: Side, p: &Path, distro: &str) -> Option<String> {
    let s = p.to_string_lossy().into_owned();
    match side {
        Side::Windows => frog_devland_env::local_path(p).then_some(s),
        Side::Wsl => {
            let rest = ["\\\\wsl.localhost\\", "\\\\wsl$\\"].iter().find_map(|pre| s.strip_prefix(pre))?;
            let (d, path) = rest.split_once('\\').unwrap_or((rest, ""));
            (d.eq_ignore_ascii_case(distro) && !distro.is_empty()).then(|| format!("/{}", path.replace('\\', "/")).trim_end_matches('/').to_owned()).map(|p| if p.is_empty() { "/".into() } else { p })
        }
    }
}

fn line(ok: bool, text: String) -> Line {
    Line { ok, text }
}

fn mcp_url(port: u16) -> String {
    format!("http://127.0.0.1:{port}/mcp")
}

/// Registra o MCP e a skill nos agentes marcados (os que existem). Bloqueia.
fn agents(env: &Env, mcp: [bool; 2], skill: [bool; 2], port: u16, token: Option<&str>, out: &mut Vec<Line>) {
    let Some(home) = frog_devland_win::system::user_profile() else { return };
    let name = frog_devland_win::app::app_name();
    for k in Kind::ALL {
        let exe = match k {
            Kind::Claude => env.claude.as_deref(),
            Kind::Codex => env.codex.as_deref(),
        };
        let Some(exe) = exe else { continue };
        if mcp[k as usize] {
            match agents::register_mcp(k, exe, home, name, &mcp_url(port), token) {
                Ok(()) => out.push(line(true, fmt(t!("MCP registrado no {}", "MCP registered in {}"), &[&k.name()]))),
                Err(e) => out.push(line(false, fmt(t!("{}: MCP não registrado ({})", "{}: MCP not registered ({})"), &[&k.name(), &e]))),
            }
        }
        if skill[k as usize] {
            match agents::install_skill(k, home, "tarefas", TAREFAS) {
                Ok(p) => out.push(line(true, fmt(t!("Skill /tarefas no {}: {}", "/tarefas skill in {}: {}"), &[&k.name(), &p.display()]))),
                Err(e) => out.push(line(false, fmt(t!("{}: skill não instalada ({})", "{}: skill not installed ({})"), &[&k.name(), &e]))),
            }
        }
    }
}

/// O "Aplicar". Bloqueia.
pub(crate) fn apply(d: &Draft, mode: Mode, orig: [bool; 4], had_token: bool, env: &Env, dir: &Path, port: u16) -> Vec<Line> {
    let mut out = Vec::new();
    // Token: liga = gera um novo (se ainda não havia); desliga = apaga.
    let token = match (d.token, had_token) {
        (true, false) => frog_devland_win::system::random_hex(24),
        (false, true) => Some(String::new()),
        _ => None,
    };
    let plan = d.plan(mode, orig, token.clone());
    match frog_devland_config::edit::apply(dir, &Change::Setup(Box::new(plan))) {
        Ok(()) => out.push(line(true, t!("Configuração gravada", "Settings saved").into())),
        Err(e) => {
            out.push(line(false, fmt(t!("Configuração não gravada: {}", "Settings not saved: {}"), &[&e])));
            return out;
        }
    }
    // O token que vale agora (o novo, ou o que já estava na config).
    let current = token.filter(|t| !t.is_empty()).or_else(|| frog_devland_config::load(dir).ok().map(|l| l.config.mcp.token).filter(|t| !t.is_empty()));
    agents(env, d.mcp, d.skill, port, current.as_deref(), &mut out);
    if d.statusline && env.claude.is_some() && !matches!(claude::statusline_state(), Ok(claude::StatusLine::Ours)) {
        match claude::statusline_on() {
            Ok(()) => out.push(line(true, t!("Status line do Claude Code ligada (a anterior foi guardada)", "Claude Code status line turned on (the previous one was saved)").into())),
            Err(e) => out.push(line(false, fmt(t!("Status line não ligada: {}", "Status line not turned on: {}"), &[&e]))),
        }
    }
    out
}

/// "Manutenção". Bloqueia.
pub(crate) fn maintain(a: Maint, env: &Env, dir: &Path, port: u16, _token_on: bool) -> Vec<Line> {
    let mut out = Vec::new();
    match a {
        Maint::Repair => {
            let token = frog_devland_config::load(dir).ok().map(|l| l.config.mcp.token).filter(|t| !t.is_empty());
            agents(env, [true; 2], [true; 2], port, token.as_deref(), &mut out);
        }
        Maint::Remove => {
            let home = frog_devland_win::system::user_profile();
            let name = frog_devland_win::app::app_name();
            for k in Kind::ALL {
                let exe = match k {
                    Kind::Claude => env.claude.as_deref(),
                    Kind::Codex => env.codex.as_deref(),
                };
                if let Some(exe) = exe {
                    let args = agents::mcp_remove_args(k, name);
                    let argv: Vec<&str> = args.iter().map(String::as_str).collect();
                    let ok = frog_devland_win::launch::output_timeout(exe, &argv, 64 * 1024, Some(std::time::Duration::from_secs(60))).is_ok_and(|r| r.0);
                    out.push(line(ok, fmt(t!("MCP retirado do {}", "MCP removed from {}"), &[&k.name()])));
                }
                if let Some(home) = home {
                    let f = k.skills_dir(home).join("tarefas").join("SKILL.md");
                    if std::fs::read_to_string(&f).is_ok_and(|t| t.contains(agents::SKILL_MARK)) {
                        let ok = std::fs::remove_file(&f).is_ok();
                        let _ = std::fs::remove_dir(f.parent().unwrap_or(&f));
                        out.push(line(ok, fmt(t!("Skill /tarefas retirada do {}", "/tarefas skill removed from {}"), &[&k.name()])));
                    }
                }
            }
            if frog_devland_win::registry::autostart_enabled() {
                let ok = frog_devland_win::registry::set_autostart(false).is_ok();
                out.push(line(ok, t!("Iniciar com o Windows desligado", "Start with Windows turned off").into()));
            }
            out.push(line(true, t!("A status line do Claude Code sai na Agent Land (Desligar)", "Turn off the Claude Code status line in Agent Land").into()));
        }
        Maint::Diagnostics => out.push(diagnostics(env)),
    }
    out
}

/// Diagnóstico sem dados pessoais: ambiente detectado + fim do log, com o perfil e o usuário trocados por
/// marcadores. Grava em `%LOCALAPPDATA%\<app>\diagnostico.txt` e mostra no Explorer. Bloqueia.
fn diagnostics(env: &Env) -> Line {
    let Some(dir) = frog_devland_win::app::local_dir() else { return line(false, t!("Pasta do app indisponível", "App folder unavailable").into()) };
    let mut s = format!("Frog Devland {}\n", env!("CARGO_PKG_VERSION"));
    s.push_str(&format!("Windows UI: {}\n", frog_devland_win::system::locale_name().unwrap_or("?")));
    s.push_str(&format!("WSL: {} distro(s) {:?}\n", env.distros.len(), env.distros.iter().map(|d| format!("{} v{}", d.name, d.version)).collect::<Vec<_>>()));
    s.push_str(&format!("Docker (Windows): {}\nWindows Terminal: {}\n", env.docker_windows.is_some(), env.wt.is_some()));
    s.push_str(&format!("Shells: {:?}\nVS Code: {}\nClaude Code: {}\nCodex: {}\n", env.shells.iter().map(|x| x.kind).collect::<Vec<_>>(), env.vscode.is_some(), env.claude.is_some(), env.codex.is_some()));
    let log = std::fs::read_to_string(dir.join("frog-devland.log")).unwrap_or_default();
    let tail: Vec<&str> = log.lines().rev().take(200).collect();
    s.push_str("\n--- log ---\n");
    for l in tail.into_iter().rev() {
        s.push_str(l);
        s.push('\n');
    }
    let s = anonymize(&s, frog_devland_win::system::user_profile());
    let p = dir.join("diagnostico.txt");
    match std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&p, s)) {
        Ok(()) => {
            let _com = frog_devland_win::launch::com_sta();
            let _ = frog_devland_win::launch::select_in_explorer(&p);
            line(true, fmt(t!("Diagnóstico salvo em {}", "Diagnostics saved to {}"), &[&p.display()]))
        }
        Err(e) => line(false, e.to_string()),
    }
}

/// Troca o caminho do perfil e o nome do usuário por marcadores (também com `/`). Puro.
pub(crate) fn anonymize(s: &str, profile: Option<&Path>) -> String {
    let Some(p) = profile else { return s.to_owned() };
    let full = p.to_string_lossy().into_owned();
    let user = p.file_name().map(|u| u.to_string_lossy().into_owned()).unwrap_or_default();
    let mut out = s.replace(&full, "%USERPROFILE%").replace(&full.replace('\\', "/"), "%USERPROFILE%");
    if user.len() >= 3 {
        out = out.replace(&user, "<usuário>");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_never_overlaps() {
        for bits in 0u8..16 {
            let on = [bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0];
            let l = layout(on, "primary");
            assert_eq!(l.len(), on.iter().filter(|x| **x).count(), "{on:?}");
            let cells: Vec<_> = l.iter().map(|s| frog_devland_config::Cells::from_arr(s.area)).collect();
            for (i, a) in cells.iter().enumerate() {
                assert!(a.valid(), "{on:?} {a:?}");
                for b in &cells[i + 1..] {
                    assert!(!a.overlaps(*b), "{on:?}: {a:?} × {b:?}");
                }
            }
        }
        let all = layout([true; 4], "primary");
        assert_eq!(all.iter().map(|s| (s.id.as_str(), s.area)).collect::<Vec<_>>(), [("tasks", [0, 0, 5, 8]), ("agents", [5, 0, 4, 4]), ("swamp", [5, 4, 4, 4]), ("dev", [9, 0, 3, 8])]);
    }

    #[test]
    fn wsl_folder_from_picker() {
        let f = |s: &str| folder_value(Side::Wsl, Path::new(s), "Ubuntu");
        assert_eq!(f(r"\\wsl.localhost\Ubuntu\home\eu\projects").as_deref(), Some("/home/eu/projects"));
        assert_eq!(f(r"\\wsl$\ubuntu\home\eu").as_deref(), Some("/home/eu"));
        assert_eq!(f(r"\\wsl.localhost\Debian\home"), None, "outra distro");
        assert_eq!(f(r"C:\x"), None);
        assert_eq!(folder_value(Side::Windows, Path::new(r"C:\Users\eu\p"), "").as_deref(), Some(r"C:\Users\eu\p"));
        assert_eq!(folder_value(Side::Windows, Path::new(r"\\srv\p"), ""), None);
    }

    #[test]
    fn anonymized_diagnostics() {
        let p = Path::new(r"C:\Users\fulano");
        let s = anonymize(r"abrindo C:\Users\fulano\x e C:/Users/fulano/y por fulano", Some(p));
        assert_eq!(s, r"abrindo %USERPROFILE%\x e %USERPROFILE%/y por <usuário>");
    }

    #[test]
    fn draft_plan_first_run() {
        let cfg = frog_devland_config::parse(frog_devland_config::DEFAULT_CONFIG, frog_devland_config::DEFAULT_THEME).unwrap().config;
        let mut d = Draft::from_config(&cfg, Mode::First);
        let env = Env { claude: Some("C:\\c.exe".into()), ..Env::default() };
        d.fill_from_env(&env, Mode::First);
        assert!(!d.wsl, "sem distro, sem WSL");
        assert_eq!((d.mcp, d.islands), ([true, false], [true, true, true, false]), "Codex ausente; ilha dos agentes ligada");
        let p = d.plan(Mode::First, d.islands, Some("tok".into()));
        assert_eq!(p.setup, Some(SETUP_VERSION));
        assert!(p.islands.is_some() && p.dev.iter().any(|(k, v)| k == "wsl" && v == "off"));
    }
}
