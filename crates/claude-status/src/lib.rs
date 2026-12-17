//! Status do Claude Code vindo da status line (`frog-statusline.exe` grava, a Claude Land lê). Puro: sem I/O.
//! Entrada documentada em code.claude.com/docs/en/statusline (`rate_limits.five_hour|seven_day`).
use serde::{Deserialize, Serialize};

/// Teto do JSON aceito (entrada da status line e `status.json`).
pub const MAX_BYTES: usize = 64 * 1024;
/// Versão do `status.json`.
pub const VERSION: u32 = 1;
/// Nome do arquivo gravado em `%APPDATA%\frog-devland\claude`.
pub const FILE: &str = "status.json";
/// Nome do executável da status line (detecção no `settings.json` do Claude Code).
pub const EXE: &str = "frog-statusline.exe";

/// Uma janela de limite: % usado (0–100) e quando renova (Unix, s).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Window {
    pub pct: f32,
    pub resets_at: i64,
}

/// O que a ilha mostra (formato próprio: só o necessário, nada mais da entrada é guardado).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub v: u32,
    /// Quando foi gravado (Unix, s).
    pub at: i64,
    /// Modelo em uso ("Opus 5.5").
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub cwd: String,
    /// Custo estimado da sessão a preço de lista (não é a fatura).
    #[serde(default)]
    pub cost_usd: Option<f64>,
    #[serde(default)]
    pub five_hour: Option<Window>,
    #[serde(default)]
    pub seven_day: Option<Window>,
    /// Transcript da sessão (`transcript_path`): a ilha lê só ele quando a sessão é do WSL.
    #[serde(default)]
    pub transcript: String,
}

#[derive(Deserialize, Default)]
struct In {
    #[serde(default)]
    model: InModel,
    #[serde(default)]
    session_id: String,
    #[serde(default)]
    cwd: String,
    #[serde(default)]
    cost: InCost,
    #[serde(default)]
    rate_limits: InLimits,
    #[serde(default)]
    transcript_path: String,
}

#[derive(Deserialize, Default)]
struct InModel {
    #[serde(default)]
    display_name: String,
}

#[derive(Deserialize, Default)]
struct InCost {
    total_cost_usd: Option<f64>,
}

#[derive(Deserialize, Default)]
struct InLimits {
    five_hour: Option<InWindow>,
    seven_day: Option<InWindow>,
}

#[derive(Deserialize)]
struct InWindow {
    used_percentage: Option<f64>,
    resets_at: Option<i64>,
}

impl InWindow {
    fn get(self) -> Option<Window> {
        let pct = self.used_percentage.filter(|p| p.is_finite())?.clamp(0.0, 100.0) as f32;
        Some(Window { pct, resets_at: self.resets_at.filter(|t| *t > 0)? })
    }
}

/// Texto curto, sem controle, até `max` caracteres (o que vem de fora vira só exibição).
fn clean(s: &str, max: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(max).collect()
}

/// Lê a entrada da status line. Campos ausentes viram vazios; JSON inválido ou grande é erro.
pub fn from_statusline(json: &str, now: i64) -> Result<Status, String> {
    if json.len() > MAX_BYTES {
        return Err("entrada grande demais".into());
    }
    let i: In = serde_json::from_str(json).map_err(|e| e.to_string())?;
    Ok(Status {
        v: VERSION,
        at: now,
        model: clean(&i.model.display_name, 48),
        session_id: clean(&i.session_id, 64),
        cwd: clean(&i.cwd, 260),
        cost_usd: i.cost.total_cost_usd.filter(|c| c.is_finite() && *c >= 0.0),
        five_hour: i.rate_limits.five_hour.and_then(InWindow::get),
        seven_day: i.rate_limits.seven_day.and_then(InWindow::get),
        transcript: clean(&i.transcript_path, 512),
    })
}

/// Junta com o gravado antes: os limites são da conta, então uma sessão que ainda não recebeu resposta
/// (sem `rate_limits`) não apaga a janela de outra que ainda vale.
pub fn merge(mut new: Status, old: Option<&Status>, now: i64) -> Status {
    if let Some(o) = old {
        let keep = |w: Option<Window>| w.filter(|w| w.resets_at > now);
        if new.five_hour.is_none() {
            new.five_hour = keep(o.five_hour);
        }
        if new.seven_day.is_none() {
            new.seven_day = keep(o.seven_day);
        }
    }
    new
}

/// Lê o `status.json`. Versão desconhecida ou grande demais = ausente.
pub fn parse(json: &str) -> Option<Status> {
    if json.len() > MAX_BYTES {
        return None;
    }
    serde_json::from_str::<Status>(json).ok().filter(|s| s.v == VERSION)
}

/// Janela ainda válida em `now` (passou do reset = zerou, o número velho não vale mais).
pub fn live(w: Option<Window>, now: i64) -> Option<Window> {
    w.filter(|w| w.resets_at > now)
}

/// Linha impressa no Claude Code: `Opus 5.5 · 5h 42% · semana 18%`.
pub fn line(s: &Status, now: i64) -> String {
    let mut parts = Vec::new();
    if !s.model.is_empty() {
        parts.push(s.model.clone());
    }
    if let Some(w) = live(s.five_hour, now) {
        parts.push(format!("5h {:.0}%", w.pct));
    }
    if let Some(w) = live(s.seven_day, now) {
        parts.push(format!("semana {:.0}%", w.pct));
    }
    parts.join(" · ")
}

/// Faixa de aviso de um % (0 = nada, 1 = ≥ 80, 2 = ≥ 95).
pub fn band(pct: f32) -> u8 {
    if pct >= 95.0 {
        2
    } else if pct >= 80.0 {
        1
    } else {
        0
    }
}

/// `status.json` (compacto).
pub fn to_json(s: &Status) -> Option<String> {
    serde_json::to_string(s).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const IN: &str = r#"{"model":{"id":"claude-opus-5-5","display_name":"Opus 5.5"},"session_id":"abc","cwd":"C:\\p","cost":{"total_cost_usd":1.25},
        "rate_limits":{"five_hour":{"used_percentage":42.4,"resets_at":2000},"seven_day":{"used_percentage":18,"resets_at":9000}},"extra":{"x":1}}"#;

    #[test]
    fn reads_statusline() {
        let s = from_statusline(IN, 1000).unwrap();
        assert_eq!(s.model, "Opus 5.5");
        assert_eq!(s.five_hour, Some(Window { pct: 42.4, resets_at: 2000 }));
        assert_eq!(s.seven_day.map(|w| w.pct), Some(18.0));
        assert_eq!(line(&s, 1000), "Opus 5.5 · 5h 42% · semana 18%");
        // Depois do reset da sessão, só a semana aparece.
        assert_eq!(line(&s, 2500), "Opus 5.5 · semana 18%");
        let back = parse(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn missing_and_bad_fields() {
        let s = from_statusline(r#"{"model":{"display_name":"Sonnet"}}"#, 5).unwrap();
        assert!(s.five_hour.is_none() && s.seven_day.is_none() && s.cost_usd.is_none());
        let s = from_statusline(r#"{"rate_limits":{"five_hour":{"used_percentage":250},"seven_day":{"used_percentage":-3,"resets_at":10}}}"#, 5).unwrap();
        assert!(s.five_hour.is_none(), "sem reset");
        assert_eq!(s.seven_day.map(|w| w.pct), Some(0.0), "limitado a 0..100");
        assert!(from_statusline("não é json", 0).is_err());
        assert!(from_statusline(&" ".repeat(MAX_BYTES + 1), 0).is_err());
        assert!(parse(r#"{"v":99,"at":1}"#).is_none());
    }

    #[test]
    fn merge_keeps_live_windows() {
        let old = from_statusline(IN, 1000).unwrap();
        let new = from_statusline(r#"{"model":{"display_name":"Haiku"}}"#, 1500).unwrap();
        let m = merge(new.clone(), Some(&old), 1500);
        assert_eq!(m.model, "Haiku");
        assert_eq!(m.five_hour, old.five_hour);
        // Janela vencida não volta.
        let m = merge(new, Some(&old), 3000);
        assert!(m.five_hour.is_none() && m.seven_day.is_some());
    }

    #[test]
    fn bands() {
        assert_eq!((band(79.9), band(80.0), band(94.9), band(95.0)), (0, 1, 1, 2));
    }

    #[test]
    fn control_chars_dropped() {
        let s = from_statusline("{\"model\":{\"display_name\":\"a\\u001b[31mb\"}}", 0).unwrap();
        assert_eq!(s.model, "a[31mb");
    }
}
