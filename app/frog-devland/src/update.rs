//! Aviso de versão nova (só com `updates = true`, escolhido no assistente): uma consulta à última release no
//! GitHub, numa thread curta, ao abrir o app. Versão maior que a deste exe = um toast com onde baixar. Nada é
//! enviado além do pedido HTTPS; nada é baixado nem instalado.
use crate::applog;

/// Repositório das releases.
const REPO: &str = "niloodev/frog-devland";

/// `"v1.2.3"` → `(1, 2, 3)`. Puro.
fn parse(v: &str) -> Option<(u32, u32, u32)> {
    let mut it = v.trim().trim_start_matches('v').split(['.', '-', '+']).map(|p| p.parse::<u32>().ok());
    Some((it.next()??, it.next()??, it.next().flatten().unwrap_or(0)))
}

/// `tag_name` que pode ir ao toast: `[0-9A-Za-z.+-]{1,32}`. Puro.
fn tag_ok(t: &str) -> bool {
    (1..=32).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'+' | b'-'))
}

/// `latest` é mais nova que `current`? Puro.
fn newer(latest: &str, current: &str) -> bool {
    matches!((parse(latest), parse(current)), (Some(a), Some(b)) if a > b)
}

/// Dispara a consulta (thread curta). Falha de rede só vai ao log.
pub fn check() {
    let _ = std::thread::Builder::new().name("devland-update".into()).stack_size(256 * 1024).spawn(|| {
        let body = match frog_devland_win::net::https_get("api.github.com", &format!("/repos/{REPO}/releases/latest"), "application/vnd.github+json", 256 * 1024) {
            Ok(b) => b,
            Err(e) => {
                applog::write("aviso", &format!("versão nova: consulta falhou ({e})"));
                return;
            }
        };
        let tag = serde_json::from_slice::<serde_json::Value>(&body).ok().and_then(|v| v.get("tag_name").and_then(|t| t.as_str()).map(str::to_owned));
        let Some(tag) = tag.filter(|t| tag_ok(t)) else { return };
        if newer(&tag, env!("CARGO_PKG_VERSION")) {
            applog::write("info", &format!("versão nova disponível: {tag}"));
            let _com = frog_devland_win::launch::com_sta();
            let title = frog_devland_i18n::fmt(frog_devland_i18n::t!("Frog Devland {} disponível", "Frog Devland {} is available"), &[&tag]);
            let body = frog_devland_i18n::fmt(frog_devland_i18n::t!("Baixe em github.com/{}/releases", "Download it from github.com/{}/releases"), &[&REPO]);
            let _ = frog_devland_win::notify::show(&title, &body);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(newer("v1.0.1", "1.0.0"));
        assert!(newer("v1.1.0", "1.0.9"));
        assert!(!newer("v1.0.0", "1.0.0"));
        assert!(!newer("v0.9.0", "1.0.0"));
        assert!(!newer("lixo", "1.0.0"));
        assert_eq!(parse("v2.3"), Some((2, 3, 0)));
        assert!(tag_ok("v1.0.0") && tag_ok("v1.2.0-rc.1+build"));
        assert!(!tag_ok("") && !tag_ok("v1.0.0 <script>") && !tag_ok("v1\n") && !tag_ok(&"1".repeat(33)));
    }
}
