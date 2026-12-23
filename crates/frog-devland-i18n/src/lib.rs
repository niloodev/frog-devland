//! Idioma da interface do Frog Devland. Os textos ficam no próprio código, os dois idiomas lado a lado:
//! `t!("Ligar", "Turn on")` (nenhuma chave para sair de sincronia, nenhum texto sem tradução). O idioma é
//! global (`set`, uma vez no início e a cada config), lido sem trava. `Pseudo` (só testes e capturas)
//! alonga e acentua o texto para achar corte e quebra de layout antes da tradução real.
use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};

/// Idioma da interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    /// Português do Brasil (o de sempre).
    #[default]
    PtBr,
    /// Inglês.
    En,
    /// Pseudo-idioma de teste: ~40% mais longo, com acentos e colchetes.
    Pseudo,
}

static LANG: AtomicU8 = AtomicU8::new(0);

/// Troca o idioma (vale para o próximo `view`).
pub fn set(l: Lang) {
    LANG.store(l as u8, Ordering::Relaxed);
}

/// Idioma atual.
pub fn lang() -> Lang {
    match LANG.load(Ordering::Relaxed) {
        1 => Lang::En,
        2 => Lang::Pseudo,
        _ => Lang::PtBr,
    }
}

/// Idioma da config (`"auto" | "pt-BR" | "en"`); `auto` segue o idioma do Windows (`system`, ex.: `pt-BR`,
/// `en-US`): português para `pt*`, inglês para o resto. Valor desconhecido = `auto`.
pub fn resolve(config: &str, system: Option<&str>) -> Lang {
    match config {
        "pt-BR" => Lang::PtBr,
        "en" => Lang::En,
        _ => match system {
            Some(s) if s.to_ascii_lowercase().starts_with("pt") => Lang::PtBr,
            Some(_) => Lang::En,
            None => Lang::En,
        },
    }
}

/// Texto no idioma atual: `t!("português", "english")`. Devolve `&'static str`.
#[macro_export]
macro_rules! t {
    ($pt:expr, $en:expr $(,)?) => {
        $crate::pick($pt, $en)
    };
}

/// Escolhe pelo idioma atual (use [`t!`]).
pub fn pick(pt: &'static str, en: &'static str) -> &'static str {
    match lang() {
        Lang::PtBr => pt,
        Lang::En => en,
        Lang::Pseudo => pseudo(pt),
    }
}

/// Texto que vai ao modelo (MCP, persona, skills): `m!("português", "english")`. Só estes dois: o pseudo-idioma é da tela.
#[macro_export]
macro_rules! m {
    ($pt:expr, $en:expr $(,)?) => {
        $crate::for_model($crate::lang(), $pt, $en)
    };
}

/// O texto para o modelo no idioma `l` (inglês só com a interface em inglês). Puro.
pub fn for_model(l: Lang, pt: &'static str, en: &'static str) -> &'static str {
    if l == Lang::En { en } else { pt }
}

/// Pseudo-tradução de `s`, guardada (cada texto é alongado uma vez só).
fn pseudo(s: &'static str) -> &'static str {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<(usize, usize), &'static str>>> = OnceLock::new();
    let mut c = CACHE.get_or_init(Default::default).lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    c.entry((s.as_ptr() as usize, s.len())).or_insert_with(|| Box::leak(pseudo_of(s).into_boxed_str()))
}

/// Puro: `[Ôlá~~]` (acentua letras, mantém `{}` e alonga ~40%).
pub fn pseudo_of(s: &str) -> String {
    let body: String = s
        .chars()
        .map(|c| match c {
            'a' => 'á',
            'e' => 'ê',
            'i' => 'î',
            'o' => 'ô',
            'u' => 'ü',
            'A' => 'Å',
            'E' => 'É',
            'O' => 'Ö',
            c => c,
        })
        .collect();
    let pad = (s.chars().count() * 2).div_ceil(5);
    format!("[{body}{}]", "~".repeat(pad))
}

/// Troca cada `{}` de `template` pelo próximo de `args`, em ordem (os textos traduzidos não podem ser
/// literais do `format!`). `{}` sobrando fica como está.
pub fn fmt(template: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(template.len() + 16 * args.len());
    let mut it = args.iter();
    let mut rest = template;
    while let Some(i) = rest.find("{}") {
        out.push_str(&rest[..i]);
        match it.next() {
            Some(a) => {
                use std::fmt::Write as _;
                let _ = write!(out, "{a}");
            }
            None => out.push_str("{}"),
        }
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

/// Número com `places` casas no separador do idioma (`13,5` em pt-BR, `13.5` em inglês).
pub fn decimal(v: f64, places: usize) -> String {
    let mut s = format!("{v:.places$}");
    if lang() != Lang::En
        && let Some(i) = s.find('.')
    {
        s.replace_range(i..=i, ",");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_auto_follows_windows() {
        assert_eq!(resolve("auto", Some("pt-BR")), Lang::PtBr);
        assert_eq!(resolve("auto", Some("en-US")), Lang::En);
        assert_eq!(resolve("auto", Some("de-DE")), Lang::En);
        assert_eq!(resolve("pt-BR", Some("en-US")), Lang::PtBr);
        assert_eq!(resolve("en", Some("pt-BR")), Lang::En);
        assert_eq!(resolve("xx", None), Lang::En, "sem saber o idioma do Windows: inglês");
    }

    #[test]
    fn fmt_fills_in_order() {
        assert_eq!(fmt("{} de {} GB", &[&3, &"16"]), "3 de 16 GB");
        assert_eq!(fmt("{} e {}", &[&1]), "1 e {}");
        assert_eq!(fmt("sem nada", &[&1]), "sem nada");
    }

    #[test]
    fn pseudo_is_longer_and_marked() {
        let p = pseudo_of("Ligar o WSL");
        assert!(p.starts_with('[') && p.ends_with(']'));
        assert!(p.chars().count() as f32 >= "Ligar o WSL".chars().count() as f32 * 1.35);
        assert!(pseudo_of("{} ativos").contains("{}"), "marcador preservado");
    }

    #[test]
    fn pick_and_decimal_by_language() {
        set(Lang::En);
        assert_eq!(t!("Ligar", "Turn on"), "Turn on");
        assert_eq!(decimal(13.54, 1), "13.5");
        set(Lang::PtBr);
        assert_eq!(t!("Ligar", "Turn on"), "Ligar");
        assert_eq!(decimal(13.54, 1), "13,5");
        set(Lang::Pseudo);
        assert!(t!("Ligar", "Turn on").starts_with("[Lîgár"));
        set(Lang::PtBr);
    }
}
