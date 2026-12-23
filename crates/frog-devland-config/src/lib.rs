//! Config (`config.toml`) e tema (`theme.toml`) do Frog Devland: tipos, defaults, validação,
//! carregamento e watcher (hot-reload). Sem `unsafe`, sem dependência de GUI.

mod color;
pub mod edit;
pub mod grid;
mod island;
mod nilo;
mod theme;
pub mod watch;

pub use color::Rgba;
pub use grid::Cells;
pub use island::{Anchor, Island, MODULES, MonitorSel, module_id, module_key};
pub use nilo::{Nilo, split_wsl_unc};
pub use theme::{Accent, Backdrop, Mode, Renderer, Space, Theme};

use serde::Deserialize;
use std::path::Path;

/// Limite de ilhas por config.
pub const MAX_ISLANDS: usize = 16;
/// Tamanho máximo aceito para cada arquivo de config.
pub const MAX_FILE_BYTES: u64 = 64 * 1024;

/// Versão atual do formato do `config.toml` (v1 = até a 0.7.x, com `[nilo]`).
pub const CONFIG_VERSION: u32 = 2;

/// O que fazer com versão nova.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpdateMode {
    /// Não consulta sozinho (só em "Procurar").
    #[default]
    Off,
    /// Consulta e avisa; nada é baixado sem pedir.
    Notify,
    /// Baixa e confere; a troca pede ok (ou entra na próxima abertura).
    Auto,
}

impl UpdateMode {
    /// Na ordem dos seletores.
    pub const ALL: [Self; 3] = [Self::Off, Self::Notify, Self::Auto];
}

/// `config.toml` completo. Chave desconhecida não é erro (vira aviso em [`Loaded::warnings`]): versões
/// futuras e a volta para uma anterior não derrubam a config.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Config {
    /// Formato (`1` se ausente: config da 0.7.x, migrada uma vez).
    #[serde(default = "v1")]
    pub version: u32,
    /// Idioma da interface: `auto` (o do Windows) | `pt-BR` | `en`.
    #[serde(default = "auto")]
    pub language: String,
    /// Versão do assistente de configuração já concluída (0 = nunca: o wizard abre).
    #[serde(default)]
    pub setup: u32,
    /// Procurar versão nova (consulta ao GitHub; ligado só por escolha). Ver [`Config::update_mode`].
    #[serde(default)]
    pub updates: bool,
    /// Com `updates`: baixar sem pedir. Chave à parte: a 1.2 lê a mesma config.
    #[serde(default)]
    pub auto_update: bool,
    /// Ilhas.
    #[serde(default, rename = "island")]
    pub islands: Vec<Island>,
    /// Ilha Dev: `[dev]` (ou o antigo `[nilo]`), já resolvida pelo `parse`.
    #[serde(skip)]
    pub nilo: Nilo,
    /// `[dev]` como veio do arquivo (resolvido em `nilo`).
    #[serde(default, rename = "dev")]
    dev_raw: Option<Nilo>,
    /// `[nilo]` (nome antigo) como veio do arquivo (resolvido em `nilo`).
    #[serde(default, rename = "nilo")]
    nilo_raw: Option<Nilo>,
    /// Agentes de IA (`[agents]`).
    #[serde(default)]
    pub agents: Agents,
    /// Swamp Land (`[swamp]`).
    #[serde(default)]
    pub swamp: Swamp,
    /// Servidor MCP local.
    #[serde(default)]
    pub mcp: Mcp,
}

fn v1() -> u32 {
    1
}

fn auto() -> String {
    "auto".into()
}

/// Idiomas aceitos em `language`.
pub const LANGUAGES: &[&str] = &["auto", "pt-BR", "en"];
/// Valores aceitos em `[dev] docker` (o 1º é o padrão).
pub const DOCKER_VALUES: &[&str] = &["auto", "windows", "wsl", "off"];
/// Valores aceitos em `[dev] editor` (o 1º é o padrão; os outros = `EditorKind::key` do `frog-devland-env`).
pub const EDITOR_VALUES: &[&str] = &["auto", "vscode", "vscode-insiders", "idea", "pycharm", "webstorm", "phpstorm", "goland", "rider", "clion", "rustrover", "rubymine"];
/// Valores aceitos em `[dev] terminal` (o 1º é o padrão).
pub const TERMINAL_VALUES: &[&str] = &["auto", "wt", "console"];
/// Valores aceitos em `[[island]] monitor` (o 1º é o padrão; = [`MonitorSel::key`]).
pub const MONITOR_VALUES: &[&str] = &["primary", "secondary", "all"];

/// `[agents]`: agentes de IA além do Claude Code (cujo `claude.exe` segue em `[dev] claude`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Agents {
    /// `codex.exe` do Codex CLI (vazio = detectar; Copilot, Antigravity e opencode são só detectados).
    pub codex: String,
    /// Cérebro do Wooglet: `claude` (o único na v1.0; `codex` numa 1.x).
    pub wooglet: String,
}

impl Default for Agents {
    fn default() -> Self {
        Self { codex: String::new(), wooglet: "claude".into() }
    }
}

/// `[swamp]`: Swamp Land.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Swamp {
    /// Lar do Wooglet (vazio = o padrão: `%USERPROFILE%\swamp` se já for dele, senão `%USERPROFILE%\.frog-devland\swamp`).
    pub home: String,
}

/// `[mcp]`: servidor MCP local (HTTP em `127.0.0.1:<port>/mcp`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Mcp {
    /// Liga o servidor.
    pub enabled: bool,
    /// Porta TCP (só loopback), 1024..=65535.
    pub port: u16,
    /// Token exigido no `Authorization: Bearer` (vazio = sem token; instalação nova nasce com um).
    pub token: String,
}

impl Default for Mcp {
    fn default() -> Self {
        Self { enabled: true, port: DEFAULT_MCP_PORT, token: String::new() }
    }
}

/// Porta padrão do MCP (a da instância do usuário).
pub const DEFAULT_MCP_PORT: u16 = 7457;
/// Porta do MCP nas instâncias de teste (`--instance`): nunca a mesma da padrão.
pub const TEST_MCP_PORT: u16 = 7458;

/// Porta em que o MCP atende de fato: numa instância de teste (`is_default = false`) com a porta padrão
/// (config copiada da do usuário), a de teste; senão, a da config. App e ponte do WSL usam esta. Puro.
pub fn effective_mcp_port(mcp: &Mcp, is_default: bool) -> u16 {
    if !is_default && mcp.port == DEFAULT_MCP_PORT { TEST_MCP_PORT } else { mcp.port }
}

impl Config {
    /// `updates` e `auto_update` juntos.
    pub fn update_mode(&self) -> UpdateMode {
        match (self.updates, self.auto_update) {
            (false, _) => UpdateMode::Off,
            (true, false) => UpdateMode::Notify,
            (true, true) => UpdateMode::Auto,
        }
    }

    /// Alguma ilha ainda sem `area` (config de antes da grade): o app migra uma vez.
    pub fn needs_migration(&self) -> bool {
        self.islands.iter().any(Island::legacy)
    }
}

/// Config + tema já validados (o que a UI consome).
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    /// Config.
    pub config: Config,
    /// Tema.
    pub theme: Theme,
    /// Chaves que esta versão não conhece (ficam no arquivo; o app só avisa no log).
    pub warnings: Vec<String>,
}

/// Conteúdo padrão escrito no primeiro uso.
pub const DEFAULT_CONFIG: &str = include_str!("../../../config/config.example.toml");
/// Tema padrão escrito no primeiro uso.
pub const DEFAULT_THEME: &str = include_str!("../../../config/theme.example.toml");

/// Nome antigo do projeto ("ferros"): a config de `%APPDATA%\ferros` é copiada uma vez para a nova pasta.
const LEGACY_DIR: &str = "ferros";

/// Cria `config.toml`/`theme.toml` padrão se ausentes; antes, copia os da pasta antiga (`%APPDATA%\ferros`,
/// irmã de `dir`; só para a pasta `frog-devland`) se existirem (migração do nome do projeto). `mcp_port`: a
/// porta do MCP na config nova (a instância de teste não disputa a da padrão).
pub fn ensure_defaults(dir: &Path, mcp_port: u16, token: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    // = `frog_devland_win::app::BASE_NAME` (este crate não depende do `win`).
    let main_dir = dir.file_name().is_some_and(|n| n == "frog-devland");
    if let Some(old) = dir.parent().map(|p| p.join(LEGACY_DIR)).filter(|o| main_dir && o.is_dir()) {
        for name in ["config.toml", "theme.toml"] {
            let (from, to) = (old.join(name), dir.join(name));
            if from.is_file() && !to.exists() {
                std::fs::copy(&from, &to)?;
            }
        }
    }
    let config = DEFAULT_CONFIG.replace(&format!("port = {DEFAULT_MCP_PORT}"), &format!("port = {mcp_port}")).replace("token = \"\"", &format!("token = \"{token}\""));
    for (name, body) in [("config.toml", config.as_str()), ("theme.toml", DEFAULT_THEME)] {
        let p = dir.join(name);
        if !p.exists() {
            std::fs::write(p, body)?;
        }
    }
    Ok(())
}

fn read_capped(p: &Path) -> Result<String, String> {
    use std::io::Read;
    let f = std::fs::File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let mut s = String::new();
    f.take(MAX_FILE_BYTES + 1).read_to_string(&mut s).map_err(|e| format!("{}: {e}", p.display()))?;
    if s.len() as u64 > MAX_FILE_BYTES {
        return Err(format!("{}: maior que {MAX_FILE_BYTES} bytes", p.display()));
    }
    Ok(s)
}

/// Faz o parse e valida textos já lidos. Erros são agregados (todos de uma vez).
pub fn parse(config: &str, theme: &str) -> Result<Loaded, Vec<String>> {
    let (config_text, theme_text) = (config, theme);
    let mut errs = Vec::new();
    let mut config: Option<Config> = toml::from_str(config).map_err(|e| errs.push(format!("config.toml: {e}"))).ok();
    let mut warnings = Vec::new();
    if let Some(c) = &mut config {
        normalize(c, &mut warnings);
    }
    let theme: Option<Theme> = toml::from_str(theme).map_err(|e| errs.push(format!("theme.toml: {e}"))).ok();
    if let Some(c) = &config {
        validate_config(c, &mut errs);
    }
    if let Some(t) = &theme {
        t.validate(&mut errs);
    }
    match (config, theme) {
        (Some(config), Some(theme)) if errs.is_empty() => Ok(Loaded { config, theme, warnings: [warnings, unknown_keys(config_text, theme_text)].concat() }),
        _ => Err(errs),
    }
}

/// Lê e valida `dir/config.toml` + `dir/theme.toml`.
pub fn load(dir: &Path) -> Result<Loaded, Vec<String>> {
    let c = read_capped(&dir.join("config.toml"));
    let t = read_capped(&dir.join("theme.toml"));
    match (c, t) {
        (Ok(c), Ok(t)) => parse(&c, &t),
        (c, t) => Err([c.err(), t.err()].into_iter().flatten().collect()),
    }
}

/// Valores fora do conjunto conhecido (de outra versão, ou digitados à mão) não derrubam a config: viram o
/// padrão com um aviso. `[nilo]` + `[dev]` juntos: vale o `[dev]`. Ilha de módulo desconhecido fica de fora.
fn normalize(c: &mut Config, warnings: &mut Vec<String>) {
    c.nilo = match (c.dev_raw.take(), c.nilo_raw.take()) {
        (Some(d), Some(_)) => {
            warnings.push("config.toml: [nilo] ignorada (use só [dev])".into());
            d
        }
        (Some(d), None) | (None, Some(d)) => d,
        (None, None) => Nilo::default(),
    };
    let lang = c.language.to_ascii_lowercase();
    c.language = match lang.as_str() {
        "auto" => "auto".into(),
        l if l.starts_with("pt") => "pt-BR".into(),
        l if l.starts_with("en") => "en".into(),
        _ => {
            warnings.push(format!("language '{}' desconhecido: usando auto ({})", c.language, LANGUAGES.join(" | ")));
            "auto".into()
        }
    };
    let mut fix = |key: &str, v: &mut String, ok: &[&str], default: &str| {
        if !ok.contains(&v.as_str()) {
            warnings.push(format!("{key} '{v}' desconhecido: usando {default} ({})", ok.join(" | ")));
            *v = default.into();
        }
    };
    fix("dev.wsl", &mut c.nilo.wsl, &["auto", "off"], "auto");
    fix("dev.docker", &mut c.nilo.docker, DOCKER_VALUES, DOCKER_VALUES[0]);
    fix("dev.editor", &mut c.nilo.editor, EDITOR_VALUES, EDITOR_VALUES[0]);
    fix("dev.terminal", &mut c.nilo.terminal, TERMINAL_VALUES, TERMINAL_VALUES[0]);
    fix("agents.wooglet", &mut c.agents.wooglet, &["claude"], "claude");
    c.islands.retain(|i| {
        let known = MODULES.contains(&i.module.as_str());
        if !known {
            warnings.push(format!("island '{}': module '{}' desconhecido nesta versão: ilha fora da tela", i.id, i.module));
        }
        known
    });
}

/// Chaves conhecidas por seção (`""` = raiz). O resto vira aviso, nunca erro. Campo novo num struct da config
/// entra aqui também (senão vira aviso falso; o teste `defaults_are_valid` pega o do exemplo).
const KNOWN: &[(&str, &[&str])] = &[
    ("", &["version", "language", "setup", "updates", "auto_update", "island", "nilo", "dev", "agents", "swamp", "mcp"]),
    ("island", &["id", "area", "anchor", "offset", "size", "monitor", "visible", "module"]),
    (
        "dev",
        &["distro", "terminal_profile", "msys_profile", "projects", "projects_wsl", "android_sdk", "android_studio", "vscode", "editor", "claude", "notify", "wsl", "docker", "terminal"],
    ),
    ("agents", &["codex", "wooglet"]),
    ("swamp", &["home"]),
    ("mcp", &["enabled", "port", "token"]),
];
const KNOWN_THEME: &[(&str, &[&str])] = &[("", &["mode", "backdrop", "renderer", "accent", "tint", "space"]), ("space", &["edge"])];

/// Chaves que esta versão não usa (`config.toml: [dev] chave`). Puro; textos já validados pelo parse.
fn unknown_keys(config: &str, theme: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (file, text, known) in [("config.toml", config, KNOWN), ("theme.toml", theme, KNOWN_THEME)] {
        let Ok(root) = text.parse::<toml::Table>() else { continue };
        let keys = |s: &str| known.iter().find(|(k, _)| *k == s).map_or(&[][..], |(_, v)| *v);
        for (k, v) in &root {
            if !keys("").contains(&k.as_str()) {
                out.push(format!("{file}: chave desconhecida '{k}'"));
                continue;
            }
            let section = if k == "nilo" { "dev" } else { k.as_str() };
            let tables: Vec<&toml::Table> = match v {
                toml::Value::Table(t) => vec![t],
                toml::Value::Array(a) => a.iter().filter_map(toml::Value::as_table).collect(),
                _ => continue,
            };
            for t in tables {
                for kk in t.keys().filter(|kk| !keys(section).contains(&kk.as_str())) {
                    out.push(format!("{file}: [{k}] chave desconhecida '{kk}'"));
                }
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    // Teto: um arquivo de 64 KiB cheio de lixo não vira milhares de avisos.
    if out.len() > 32 {
        let n = out.len() - 32;
        out.truncate(32);
        out.push(format!("… e mais {n} chaves desconhecidas"));
    }
    out
}

/// `[mcp] token` aceito: vazio ou `[A-Za-z0-9_-]{16,128}` (vai num cabeçalho HTTP e no `mcp.json` do Wooglet).
pub fn mcp_token_ok(t: &str) -> bool {
    t.is_empty() || ((16..=128).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
}

fn validate_config(c: &Config, errs: &mut Vec<String>) {
    c.nilo.validate(errs);
    if !(c.agents.codex.is_empty() || (nilo::valid_win_path(&c.agents.codex) && c.agents.codex.to_ascii_lowercase().ends_with(".exe"))) {
        errs.push("agents.codex: caminho absoluto do codex.exe".into());
    }
    if !(c.swamp.home.is_empty() || nilo::valid_win_path(&c.swamp.home)) {
        errs.push("swamp.home: caminho absoluto do Windows (ex.: C:\\Users\\eu\\swamp)".into());
    }
    if c.islands.len() > MAX_ISLANDS {
        errs.push(format!("no máximo {MAX_ISLANDS} ilhas"));
    }
    let mut ids = std::collections::HashSet::new();
    for s in &c.islands {
        s.validate(errs);
        if !ids.insert(s.id.as_str()) {
            errs.push(format!("island '{}': id duplicado", s.id));
        }
    }
    if c.mcp.port < 1024 {
        errs.push("mcp.port deve ser 1024..=65535".into());
    }
    if !mcp_token_ok(&c.mcp.token) {
        errs.push("mcp.token: vazio ou de 16 a 128 caracteres entre A-Z, a-z, 0-9, _ e -".into());
    }
    // Ilhas visíveis que podem dividir um monitor não podem dividir células.
    let vis: Vec<&Island> = c.islands.iter().filter(|s| s.visible).collect();
    for (i, a) in vis.iter().enumerate() {
        for b in &vis[i + 1..] {
            // Config antiga ainda sem `area`: a migração resolve (não recusa antes de migrar).
            if !a.legacy() && !b.legacy() && a.shares_monitor(b) && a.cells().overlaps(b.cells()) {
                errs.push(format!("island '{}' e '{}' se sobrepõem na grade (area)", a.id, b.id));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ensure_defaults_sets_port_and_skips_legacy_for_other_dirs() {
        let base = std::env::temp_dir().join(format!("devland-defaults-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("ferros")).unwrap();
        std::fs::write(base.join(r"ferros\config.toml"), "# antiga").unwrap();
        // Instância de teste: porta própria e nada copiado da pasta antiga.
        let dev = base.join("frog-devland-dev");
        ensure_defaults(&dev, 7458, "abc123abc123abc123").unwrap();
        let fresh = load(&dev).expect("config nova válida").config;
        assert_eq!((fresh.mcp.port, fresh.mcp.token.as_str()), (7458, "abc123abc123abc123"), "o exemplo precisa ter `port = 7457` e `token = \"\"` literais");
        // Pasta principal: a antiga é copiada (migração do nome do projeto).
        let main = base.join("frog-devland");
        ensure_defaults(&main, 7457, "").unwrap();
        assert_eq!(std::fs::read_to_string(main.join("config.toml")).unwrap(), "# antiga");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn defaults_are_valid() {
        let l = parse(DEFAULT_CONFIG, DEFAULT_THEME).expect("exemplos devem validar");
        assert!(!l.config.islands.is_empty());
        assert_eq!(l.theme.renderer, Renderer::Cpu, "CPU é o padrão");
        let g = parse(DEFAULT_CONFIG, "renderer = \"gpu\"").unwrap();
        assert_eq!(g.theme.renderer.iced_backend(), "wgpu");
        assert!(parse(DEFAULT_CONFIG, "renderer = \"vulkan\"").is_err());
    }

    #[test]
    fn errors_are_aggregated() {
        let cfg = r#"
            [[island]]
            id = "a"
            module = "nilo"
            size = [10, 10]
            [[island]]
            id = "a"
            module = "nilo"
            size = [300, 300]
        "#;
        let errs = parse(cfg, DEFAULT_THEME).unwrap_err();
        assert!(errs.iter().any(|e| e.contains("duplicado")), "{errs:?}");
        assert!(errs.iter().any(|e| e.contains("size")), "{errs:?}");
    }

    #[test]
    fn mcp_token_is_validated() {
        let with = |t: &str| parse(&format!("{DEFAULT_CONFIG}\n").replace("token = \"\"", &format!("token = \"{t}\"")), DEFAULT_THEME);
        assert!(with("").is_ok() && with("0123456789abcdef_-AZ").is_ok());
        for bad in ["curto", "tem espaço no meio 123", "aspas\\\"x0123456789", &"a".repeat(129)] {
            let errs = with(bad).unwrap_err();
            assert!(errs.iter().any(|e| e.contains("mcp.token")), "{bad}: {errs:?}");
        }
    }

    #[test]
    fn deep_nesting_is_error_not_overflow() {
        let deep = format!("a = {}", "[".repeat(40_000));
        assert!(parse(&deep, DEFAULT_THEME).is_err());
    }

    #[test]
    fn unknown_fields_warn_not_fail() {
        // Chave de uma versão futura (ou de antes) não derruba a config: vira aviso.
        let l = parse("future = 1\n[dev]\nfoo = 1\n[[island]]\nid = \"d\"\narea = [0,0,3,8]\nmodule = \"dev\"\ncolor = \"x\"", DEFAULT_THEME).expect("aceita");
        assert_eq!(l.warnings.len(), 3, "{:?}", l.warnings);
        assert_eq!(l.config.islands[0].module, "nilo", "`dev` é o nome novo da ilha Dev");
        assert!(parse(DEFAULT_CONFIG, DEFAULT_THEME).unwrap().warnings.is_empty());
    }

    #[test]
    fn v1_config_of_today_still_loads() {
        // Formato da 0.7.x: `[nilo]`, `module = "nilo"`, sem `version`.
        let old = "[[island]]\nid = \"dev\"\nmonitor = \"secondary\"\nmodule = \"nilo\"\narea = [0, 0, 4, 3]\n\n[nilo]\ndistro = \"Ubuntu\"\nprojects = 'C:\\Users\\eu\\projects'\nprojects_wsl = \"/home/eu/projects-wsl\"\n";
        let l = parse(old, DEFAULT_THEME).expect("config da 0.7.x continua valendo");
        assert_eq!((l.config.version, l.config.nilo.distro.as_str(), l.config.nilo.projects_wsl.as_str()), (1, "Ubuntu", "/home/eu/projects-wsl"));
        assert!(l.warnings.is_empty());
    }

    #[test]
    fn unknown_values_fall_back_with_a_warning() {
        // Valores de outra versão (ou digitados à mão) não derrubam a config.
        let c = "language = \"en-US\"\n[dev]\ndocker = \"podman\"\n[agents]\nwooglet = \"codex\"\n[[island]]\nid = \"x\"\narea = [0,0,3,8]\nmodule = \"futuro\"\n[[island]]\nid = \"t\"\narea = [3,0,3,8]\nmodule = \"tasks\"";
        let l = parse(c, DEFAULT_THEME).expect("aceita");
        assert_eq!((l.config.language.as_str(), l.config.nilo.docker.as_str(), l.config.agents.wooglet.as_str()), ("en", "auto", "claude"));
        assert_eq!(l.config.islands.len(), 1, "só a ilha de módulo desconhecido fica de fora");
        assert_eq!(l.warnings.len(), 3, "{:?}", l.warnings);
        assert_eq!(parse("language = \"pt-br\"", DEFAULT_THEME).unwrap().config.language, "pt-BR");
    }

    #[test]
    fn nilo_and_dev_together_prefer_dev() {
        let l = parse("[nilo]\ndistro = \"Velha\"\n[dev]\ndistro = \"Nova\"", DEFAULT_THEME).expect("aceita");
        assert_eq!(l.config.nilo.distro, "Nova");
        assert!(l.warnings.iter().any(|w| w.contains("[nilo] ignorada")), "{:?}", l.warnings);
    }

    #[test]
    fn every_known_key_is_known() {
        // Uma config com todas as chaves de todas as seções não gera aviso (lista `KNOWN` em dia).
        let full = "version = 2\nlanguage = \"auto\"\nsetup = 1\nupdates = false\nauto_update = false\n[[island]]\nid = \"d\"\narea = [0,0,3,8]\nanchor = \"top-right\"\noffset = [0, 0]\nsize = [300, 300]\nmonitor = \"primary\"\nvisible = true\nmodule = \"dev\"\n\
            [dev]\ndistro = \"U\"\nterminal_profile = \"U\"\nmsys_profile = \"\"\nprojects = ''\nprojects_wsl = \"\"\nandroid_sdk = ''\nandroid_studio = ''\nvscode = ''\neditor = \"auto\"\nclaude = ''\nnotify = true\nwsl = \"auto\"\ndocker = \"auto\"\nterminal = \"auto\"\n\
            [agents]\ncodex = ''\nwooglet = \"claude\"\n[swamp]\nhome = ''\n[mcp]\nenabled = true\nport = 7457\ntoken = \"\"\n";
        let theme = "mode = \"system\"\nbackdrop = \"system\"\nrenderer = \"cpu\"\naccent = \"system\"\ntint = 0.6\n[space]\nedge = 16\n";
        let l = parse(full, theme).expect("válida");
        assert!(l.warnings.is_empty(), "{:?}", l.warnings);
        // E a config acima tem mesmo todas as chaves de `KNOWN` (`[nilo]` é o nome antigo de `[dev]`).
        for (sec, keys) in KNOWN {
            for k in keys.iter().filter(|k| !(sec.is_empty() && **k == "nilo")) {
                let there = if sec.is_empty() { [format!("\n{k} = "), format!("[{k}]"), format!("[[{k}]]")].iter().any(|p| full.contains(p.as_str())) || full.starts_with(&format!("{k} = ")) } else { full.contains(&format!("\n{k} = ")) };
                assert!(there, "falta [{sec}] {k} no teste");
            }
        }
    }

    #[test]
    fn accepted_values_match_the_types() {
        use MonitorSel as M;
        assert_eq!([M::Primary, M::Secondary, M::All].map(M::key), MONITOR_VALUES);
        assert_eq!(DOCKER_VALUES[0], Nilo::default().docker);
        assert_eq!(TERMINAL_VALUES[0], Nilo::default().terminal);
        assert_eq!(EDITOR_VALUES[0], Nilo::default().editor);
    }

    #[test]
    fn test_instances_never_share_the_default_port() {
        let m = |port| Mcp { port, ..Mcp::default() };
        assert_eq!(effective_mcp_port(&Mcp::default(), true), DEFAULT_MCP_PORT);
        assert_eq!(effective_mcp_port(&Mcp::default(), false), TEST_MCP_PORT);
        assert_eq!(effective_mcp_port(&m(9000), false), 9000, "porta escolhida fica");
        assert_eq!(effective_mcp_port(&m(9000), true), 9000);
    }
}
