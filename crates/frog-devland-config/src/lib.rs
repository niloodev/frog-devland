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
pub use island::{Anchor, Island, MODULES, MonitorSel};
pub use nilo::Nilo;
pub use theme::{Accent, Backdrop, Mode, Renderer, Space, Theme};

use serde::Deserialize;
use std::path::Path;

/// Limite de ilhas por config.
pub const MAX_ISLANDS: usize = 16;
/// Tamanho máximo aceito para cada arquivo de config.
pub const MAX_FILE_BYTES: u64 = 64 * 1024;

/// `config.toml` completo.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Ilhas.
    #[serde(default, rename = "island")]
    pub islands: Vec<Island>,
    /// Ilha Dev.
    #[serde(default)]
    pub nilo: Nilo,
    /// Servidor MCP local.
    #[serde(default)]
    pub mcp: Mcp,
}

/// `[mcp]`: servidor MCP local (HTTP em `127.0.0.1:<port>/mcp`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mcp {
    /// Liga o servidor.
    pub enabled: bool,
    /// Porta TCP (só loopback), 1024..=65535.
    pub port: u16,
}

impl Default for Mcp {
    fn default() -> Self {
        Self { enabled: true, port: 7457 }
    }
}

impl Config {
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
pub fn ensure_defaults(dir: &Path, mcp_port: u16) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let main_dir = dir.file_name().is_some_and(|n| n == "frog-devland");
    if let Some(old) = dir.parent().map(|p| p.join(LEGACY_DIR)).filter(|o| main_dir && o.is_dir()) {
        for name in ["config.toml", "theme.toml"] {
            let (from, to) = (old.join(name), dir.join(name));
            if from.is_file() && !to.exists() {
                std::fs::copy(&from, &to)?;
            }
        }
    }
    let config = DEFAULT_CONFIG.replace("port = 7457", &format!("port = {mcp_port}"));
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
    let mut errs = Vec::new();
    let config: Option<Config> = toml::from_str(config).map_err(|e| errs.push(format!("config.toml: {e}"))).ok();
    let theme: Option<Theme> = toml::from_str(theme).map_err(|e| errs.push(format!("theme.toml: {e}"))).ok();
    if let Some(c) = &config {
        validate_config(c, &mut errs);
    }
    if let Some(t) = &theme {
        t.validate(&mut errs);
    }
    match (config, theme) {
        (Some(config), Some(theme)) if errs.is_empty() => Ok(Loaded { config, theme }),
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

fn validate_config(c: &Config, errs: &mut Vec<String>) {
    c.nilo.validate(errs);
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
        ensure_defaults(&dev, 7458).unwrap();
        assert_eq!(load(&dev).expect("config nova válida").config.mcp.port, 7458, "o exemplo precisa ter `port = 7457` literal");
        // Pasta principal: a antiga é copiada (migração do nome do projeto).
        let main = base.join("frog-devland");
        ensure_defaults(&main, 7457).unwrap();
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
    fn deep_nesting_is_error_not_overflow() {
        let deep = format!("a = {}", "[".repeat(40_000));
        assert!(parse(&deep, DEFAULT_THEME).is_err());
    }

    #[test]
    fn unknown_fields_rejected() {
        assert!(parse("[nilo]\nfoo = 1", DEFAULT_THEME).is_err());
        assert!(parse("[[surface]]\nid = \"x\"", DEFAULT_THEME).is_err(), "esquema antigo é rejeitado");
    }
}
