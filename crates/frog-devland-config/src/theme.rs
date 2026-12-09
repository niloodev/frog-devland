//! `theme.toml`: segue o Windows 11 (claro/escuro e cor de destaque do sistema), com overrides opcionais.
use crate::Rgba;
use serde::{Deserialize, Deserializer};

/// Claro/escuro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Segue o Windows (padrão).
    #[default]
    System,
    /// Sempre escuro.
    Dark,
    /// Sempre claro.
    Light,
}

/// Material de fundo (DWM).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backdrop {
    /// Igual à barra do Windows (padrão): Acrylic com "Efeitos de transparência" ligados, sólido sem.
    #[default]
    System,
    /// Mica: tingido pelo papel de parede.
    Mica,
    /// Acrylic: vidro com desfoque.
    Acrylic,
    /// Sem material: cor sólida do tema.
    None,
}

/// Renderizador (lido só ao iniciar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Renderer {
    /// tiny-skia na CPU (padrão): ~25 MB, sem Mica/Acrylic (janela sólida).
    #[default]
    Cpu,
    /// wgpu na GPU (DX12): Mica/Acrylic, mas o driver custa ~150 MB a mais (ADR 0001).
    Gpu,
}

impl Renderer {
    /// Valor de `ICED_BACKEND` para o iced.
    pub fn iced_backend(self) -> &'static str {
        match self {
            Self::Cpu => "tiny-skia",
            Self::Gpu => "wgpu",
        }
    }
}

/// Cor de destaque: a do sistema (`"system"`, padrão) ou fixa (`"#RRGGBB"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Accent {
    /// A do Windows (ao vivo).
    #[default]
    System,
    /// Fixa.
    Fixed(Rgba),
}

impl<'de> Deserialize<'de> for Accent {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        if s == "system" {
            return Ok(Self::System);
        }
        Rgba::parse(&s).map(Self::Fixed).ok_or_else(|| serde::de::Error::custom("accent: \"system\" ou \"#RRGGBB\""))
    }
}

/// Espaçamentos (DIPs).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Space {
    /// Ilha ↔ borda da área de trabalho.
    pub edge: u16,
}

impl Default for Space {
    fn default() -> Self {
        Self { edge: 16 }
    }
}

/// Tema.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Theme {
    /// Claro/escuro.
    pub mode: Mode,
    /// Material de fundo (só com `renderer = "gpu"`).
    pub backdrop: Backdrop,
    /// Renderizador.
    pub renderer: Renderer,
    /// Cor de destaque.
    pub accent: Accent,
    /// Camada do tema sobre o material (0 = só o material, 1 = sólido). Escurece/clareia o acrílico.
    pub tint: f32,
    /// Espaçamentos.
    pub space: Space,
}

impl Default for Theme {
    fn default() -> Self {
        Self { mode: Mode::default(), backdrop: Backdrop::default(), renderer: Renderer::default(), accent: Accent::default(), tint: 0.6, space: Space::default() }
    }
}

impl Theme {
    pub(crate) fn validate(&self, errs: &mut Vec<String>) {
        if !(0.0..=1.0).contains(&self.tint) {
            errs.push("theme: tint fora de 0..1".into());
        }
        if self.space.edge > 256 {
            errs.push("theme: space.edge > 256".into());
        }
    }
}
