//! `[[island]]`: onde cada ilha aparece (células da grade). Ilhas vivem no desktop (atrás das janelas).
use crate::grid::{COLS, Cells, ROWS};
use serde::Deserialize;

/// Âncora (legado, antes da grade: só para migrar configs antigas).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Anchor {
    /// Canto superior esquerdo.
    TopLeft,
    /// Topo, centro.
    Top,
    /// Canto superior direito (padrão).
    #[default]
    TopRight,
    /// Esquerda, centro.
    Left,
    /// Centro.
    Center,
    /// Direita, centro.
    Right,
    /// Canto inferior esquerdo.
    BottomLeft,
    /// Base, centro.
    Bottom,
    /// Canto inferior direito.
    BottomRight,
}

impl Anchor {
    /// Alinhamento `(x, y)` em -1/0/1.
    pub fn align(self) -> (i8, i8) {
        match self {
            Self::TopLeft => (-1, -1),
            Self::Top => (0, -1),
            Self::TopRight => (1, -1),
            Self::Left => (-1, 0),
            Self::Center => (0, 0),
            Self::Right => (1, 0),
            Self::BottomLeft => (-1, 1),
            Self::Bottom => (0, 1),
            Self::BottomRight => (1, 1),
        }
    }
}

/// Em quais monitores a ilha aparece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MonitorSel {
    /// Só no principal (padrão).
    #[default]
    Primary,
    /// No primeiro monitor que não é o principal; com um monitor só, no principal.
    Secondary,
    /// Uma cópia por monitor conectado (acompanha conectar/desconectar).
    All,
}

impl MonitorSel {
    /// Valor no `config.toml`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Secondary => "secondary",
            Self::All => "all",
        }
    }
}

/// Módulos de ilha conhecidos.
pub const MODULES: &[&str] = &["nilo", "tasks", "claude", "swamp"];

/// Uma ilha declarada em `config.toml`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Island {
    /// Identificador único (`[a-z0-9_-]`, 1–32).
    pub id: String,
    /// Células da grade `[col, linha, largura, altura]` (0-based; ver [`crate::grid`]). `None` = config
    /// antiga: sai de `anchor`/`size` ([`Island::cells`]) até a migração gravar.
    #[serde(default)]
    pub area: Option<[u8; 4]>,
    /// Legado (antes da grade): âncora.
    #[serde(default)]
    pub anchor: Option<Anchor>,
    /// Legado: deslocamento (ignorado).
    #[serde(default)]
    pub offset: Option<[i32; 2]>,
    /// Legado: largura × altura máxima (DIPs).
    #[serde(default)]
    pub size: Option<[u32; 2]>,
    /// Monitores.
    #[serde(default)]
    pub monitor: MonitorSel,
    /// Visível.
    #[serde(default = "yes")]
    pub visible: bool,
    /// Módulo que a ilha mostra (ver [`MODULES`]). Nomes novos da v1.0 (`dev`, `agents`) viram os internos.
    #[serde(deserialize_with = "module_alias")]
    pub module: String,
}

fn yes() -> bool {
    true
}

/// Nome do módulo no `config.toml` → id interno: `dev` = `nilo` (ilha Dev), `agents` = `claude` (ilha dos
/// agentes). Os antigos continuam valendo.
pub fn module_id(name: &str) -> &str {
    match name {
        "dev" => "nilo",
        "agents" => "claude",
        n => n,
    }
}

/// Id interno → nome gravado no `config.toml` da v1.0 (inverso de [`module_id`]).
pub fn module_key(id: &str) -> &str {
    match id {
        "nilo" => "dev",
        "claude" => "agents",
        n => n,
    }
}

fn module_alias<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let s = String::deserialize(d)?;
    Ok(module_id(&s).to_owned())
}

/// Id válido (`[a-z0-9_-]`, 1–32).
pub(crate) fn valid_id(s: &str) -> bool {
    (1..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

impl Island {
    /// Células ocupadas. Config antiga: largura pela `size` numa tela nominal de 1920 DIPs (célula de
    /// 160), altura toda, encostada no lado da `anchor`.
    pub fn cells(&self) -> Cells {
        if let Some(a) = self.area {
            return Cells::from_arr(a);
        }
        let w = self.size.map_or(3, |s| ((s[0] as f32 / 160.0).round() as u8).clamp(1, COLS));
        let x = match self.anchor.unwrap_or_default().align().0 {
            -1 => 0,
            0 => (COLS - w) / 2,
            _ => COLS - w,
        };
        Cells { x, y: 0, w, h: ROWS }
    }

    /// Ainda no formato antigo (sem `area`).
    pub fn legacy(&self) -> bool {
        self.area.is_none()
    }

    /// Pode dividir monitor com `o` (`primary` × `secondary` ficam em monitores diferentes quando há dois).
    pub fn shares_monitor(&self, o: &Self) -> bool {
        !matches!((self.monitor, o.monitor), (MonitorSel::Primary, MonitorSel::Secondary) | (MonitorSel::Secondary, MonitorSel::Primary))
    }

    pub(crate) fn validate(&self, errs: &mut Vec<String>) {
        let id = &self.id;
        if !valid_id(id) {
            errs.push(format!("island '{id}': id deve ser [a-z0-9_-], 1–32"));
        }
        if let Some(a) = self.area
            && !Cells::from_arr(a).valid()
        {
            errs.push(format!("island '{id}': area fora da grade {COLS}×{ROWS} ([col, linha, largura, altura], 0-based)"));
        }
        if let Some([w, h]) = self.size
            && (!(48..=1600).contains(&w) || !(48..=1600).contains(&h))
        {
            errs.push(format!("island '{id}': size fora de 48..1600"));
        }
        // `unsigned_abs`: `i32::MIN.abs()` estoura (em release vira negativo e passaria).
        if self.offset.is_some_and(|o| o.iter().any(|v| v.unsigned_abs() > 4000)) {
            errs.push(format!("island '{id}': offset fora de ±4000"));
        }
        if !MODULES.contains(&self.module.as_str()) {
            errs.push(format!("island '{id}': module '{}' desconhecido (conhecidos: {})", self.module, MODULES.join(", ")));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_converts_to_cells() {
        let i: Island = toml::from_str("id = \"dev\"\nanchor = \"top-right\"\nsize = [400, 640]\nmodule = \"nilo\"").unwrap();
        assert!(i.legacy());
        assert_eq!(i.cells(), Cells { x: 9, y: 0, w: 3, h: 8 });
        let j: Island = toml::from_str("id = \"t\"\narea = [0, 0, 9, 8]\nmodule = \"tasks\"").unwrap();
        assert_eq!(j.cells(), Cells { x: 0, y: 0, w: 9, h: 8 });
    }
}
