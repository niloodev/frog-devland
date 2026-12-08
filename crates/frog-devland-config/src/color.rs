//! Cor RGBA a partir de `"#RRGGBB"` ou `"#RRGGBBAA"`.
use serde::{Deserialize, Deserializer};

/// Cor sRGB 8 bits por canal, alpha reto (não premultiplicado).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    /// Vermelho.
    pub r: u8,
    /// Verde.
    pub g: u8,
    /// Azul.
    pub b: u8,
    /// Alpha (255 = opaco).
    pub a: u8,
}

impl Rgba {
    /// Constrói a partir de canais.
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Parse de `#RRGGBB` / `#RRGGBBAA`.
    pub fn parse(s: &str) -> Option<Self> {
        let h = s.strip_prefix('#')?;
        if !(h.len() == 6 || h.len() == 8) || !h.is_ascii() {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
        let a = if h.len() == 8 { byte(6)? } else { 255 };
        Some(Self::new(byte(0)?, byte(2)?, byte(4)?, a))
    }
}

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Rgba::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("cor inválida '{s}' (use #RRGGBB ou #RRGGBBAA)")))
    }
}

#[cfg(test)]
mod tests {
    use super::Rgba;

    #[test]
    fn parses() {
        assert_eq!(Rgba::parse("#102030"), Some(Rgba::new(16, 32, 48, 255)));
        assert_eq!(Rgba::parse("#10203080"), Some(Rgba::new(16, 32, 48, 128)));
        for bad in ["102030", "#12345", "#GG0000", "#ééé"] {
            assert_eq!(Rgba::parse(bad), None, "{bad}");
        }
    }
}
