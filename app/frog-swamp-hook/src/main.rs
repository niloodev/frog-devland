//! Hooks de memória do Wooglet, chamados pelo Claude Code (vai ao lado do `frog-devland.exe`; só lê).
//! - `session-start`: imprime `memoria/agora.md` e o diário de ontem e de hoje (o stdout entra no contexto,
//!   também depois de compactar).
//! - `pre-compact`: imprime o que o resumo precisa preservar.
//!
//! Um `en` no fim do comando (posto pelo app) troca o idioma; sem ele, português.
//! Nunca falha alto: sem lar ou sem memória, imprime só o que tiver.

use std::io::Read;
use std::path::{Path, PathBuf};


/// Teto do que vai para o contexto por arquivo e no total (o Claude Code corta saída de hook em ~10 mil).
const MAX_CHARS: usize = 4_000;
const MAX_TOTAL: usize = 9_000;

const PRE_COMPACT_EN: &str = "When summarizing this conversation, keep: what the person asked for and isn't done yet, the decisions made (and why), files and commands that matter, preferences the person showed and the mood of the conversation. Drop long tool output and attempts that didn't work. After compacting, the memory (memoria/agora.md and the diary) comes back by itself.";
const PRE_COMPACT: &str = "Ao resumir esta conversa, preserve: o que a pessoa pediu e ainda não foi feito, as decisões tomadas (com o porquê), arquivos e comandos que importam, preferências que a pessoa mostrou e o humor da conversa. Descarte saídas longas de ferramentas e tentativas que não deram certo. Depois de compactar, a memória (memoria/agora.md e o diário) volta sozinha.";

fn day(y: u16, m: u8, d: u8) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

/// Lê um arquivo com teto, mantendo o fim (o mais recente) se passar.
fn read_tail(p: &Path) -> Option<String> {
    let mut raw = Vec::new();
    std::fs::File::open(p).ok()?.take(256 * 1024).read_to_end(&mut raw).ok()?;
    let s = String::from_utf8_lossy(&raw).into_owned();
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let n = s.chars().count();
    Some(if n > MAX_CHARS { format!("(…)\n{}", s.chars().skip(n - MAX_CHARS).collect::<String>()) } else { s.to_string() })
}

/// O contexto do começo da sessão (puro, para teste).
fn session_start(lar: &Path, yesterday: &str, today: &str, en: bool) -> String {
    let mut out = String::from(if en { "[Wooglet's memory]\n" } else { "[Memória do Wooglet]\n" });
    if let Some(a) = read_tail(&lar.join("memoria").join("agora.md")) {
        out.push_str(&format!("\n## memoria/agora.md\n{a}\n"));
    }
    for d in [yesterday, today] {
        if let Some(t) = read_tail(&lar.join("memoria").join("diario").join(format!("{d}.md"))) {
            out.push_str(&if en { format!("\n## Diary for {d}\n{t}\n") } else { format!("\n## Diário de {d}\n{t}\n") });
        }
    }
    out.push_str(&if en { format!("\nToday is {today}.\n") } else { format!("\nHoje é {today}.\n") });
    if out.chars().count() > MAX_TOTAL {
        out = out.chars().take(MAX_TOTAL).collect::<String>() + "\n(…)\n";
    }
    out
}

/// O lar: o argumento que o app gravou no comando, senão o lar padrão (`app::swamp_home`). Nunca o `cwd`
/// do stdin (a sessão pode estar noutra pasta, e um repo qualquer plantaria "memória").
fn lar(arg: Option<String>) -> PathBuf {
    let mut input = String::new();
    let _ = std::io::stdin().take(64 * 1024).read_to_string(&mut input);
    arg.map(PathBuf::from).or_else(frog_devland_win::app::swamp_home).unwrap_or_default()
}

fn main() {
    let en = |n: usize| std::env::args().nth(n).as_deref() == Some("en");
    match std::env::args().nth(1).as_deref() {
        Some("session-start") => {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
            let (y, m, d) = frog_devland_win::system::today();
            let yest = frog_devland_win::system::local_time(now - 86_400).map(|t| day(t.year, t.month, t.day)).unwrap_or_default();
            print!("{}", session_start(&lar(std::env::args().nth(2)), &yest, &day(y, m, d), en(3)));
        }
        Some("pre-compact") => {
            let _ = lar(None);
            print!("{}", if en(2) { PRE_COMPACT_EN } else { PRE_COMPACT });
        }
        _ => eprintln!("uso: frog-swamp-hook session-start | pre-compact"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn junta_agora_e_os_dois_dias() {
        let root = std::env::temp_dir().join(format!("wooglet-hook-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("memoria").join("diario")).unwrap();
        std::fs::write(root.join("memoria").join("agora.md"), "gosta de farpinhas").unwrap();
        std::fs::write(root.join("memoria").join("diario").join("2026-12-16.md"), "limpou o Downloads").unwrap();
        let out = session_start(&root, "2026-12-16", "2026-12-17", false);
        let en = session_start(&root, "2026-12-16", "2026-12-17", true);
        assert!(en.contains("gosta de farpinhas") && en.contains("Diary for 2026-12-16") && en.contains("Today is 2026-12-17") && !en.contains("Hoje"));
        assert!(out.contains("gosta de farpinhas") && out.contains("Diário de 2026-12-16") && out.contains("Hoje é 2026-12-17"));
        assert!(!out.contains("Diário de 2026-12-17"), "dia sem arquivo não aparece");
        std::fs::write(root.join("memoria").join("agora.md"), "x".repeat(MAX_CHARS + 10)).unwrap();
        assert!(session_start(&root, "a", "b", false).contains("(…)"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
