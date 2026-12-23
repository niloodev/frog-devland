//! Atualização do app (ADR 0008): manifesto assinado, pacote preparado em `%LOCALAPPDATA%\<app>\update` e a
//! troca dos exes na própria pasta, com volta atrás. Sem UI e sem `unsafe`. Bloqueia (rede, disco).
#[cfg(all(feature = "test-source", not(debug_assertions)))]
compile_error!("test-source aceita chave e origem do ambiente: nunca numa release");

mod applier;
mod manifest;
mod stage;
mod swap;

pub use applier::{APPLY_ARG, SKIP_ARG, UPDATED_ARG, apply_args, hand_over, is_applier, own_args, run as run_applier};
pub use manifest::{Item, Release, newer, public_key};
pub use stage::{Found, Source, Staged, check, clean, download, failed, staged};
pub use swap::{interrupted, recover, sweep, writable};

/// Os exes do pacote; o primeiro é o app. A troca é sempre dos quatro.
pub const FILES: [&str; 4] = ["frog-devland.exe", "frog-statusline.exe", "frog-swamp-hook.exe", "frog-mcp-bridge.exe"];
/// Tamanho máximo aceito para o zip e para cada exe.
pub const MAX_FILE: u64 = 128 * 1024 * 1024;

/// Pasta de trabalho da atualização.
pub fn root() -> Option<std::path::PathBuf> {
    frog_devland_win::app::local_dir().map(|d| d.join("update"))
}

/// Pasta do app, se quem o atualiza não é o winget (não confere se dá para trocar: [`can_self_update`]).
pub fn app_dir() -> Option<std::path::PathBuf> {
    let exe = frog_devland_win::app::exe().ok().filter(|e| !frog_devland_win::app::is_winget(e))?;
    exe.parent().map(Into::into)
}

/// Por que esta cópia não se troca sozinha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    /// Quem atualiza é o winget.
    Winget,
    /// Não é uma instalação completa (compilada aqui, aberta do zip, exe com outro nome, sem chave).
    NotInstalled,
    /// Sem permissão de escrita na pasta do app.
    ReadOnly,
}

/// Esta cópia pode se atualizar sozinha? Devolve a pasta do app. Bloqueia (disco).
pub fn can_self_update() -> Result<std::path::PathBuf, Blocked> {
    let exe = frog_devland_win::app::exe().map_err(|_| Blocked::NotInstalled)?;
    if frog_devland_win::app::is_winget(&exe) {
        return Err(Blocked::Winget);
    }
    let dir = exe.parent().ok_or(Blocked::NotInstalled)?.to_path_buf();
    let named = exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case(FILES[0]));
    let real = cfg!(feature = "test-source") || frog_devland_win::app::installed(FILES[1]);
    if !(named && real && public_key().is_some() && FILES.iter().all(|f| dir.join(f).is_file())) {
        return Err(Blocked::NotInstalled);
    }
    if writable(&dir) { Ok(dir) } else { Err(Blocked::ReadOnly) }
}

#[cfg(test)]
mod tests {
    use super::FILES;

    /// Os scripts da release têm a própria lista: um exe a mais ou a menos e toda cópia instalada recusa a versão.
    #[test]
    fn the_release_ships_the_same_files() {
        let (sign, ci, winget) = (include_str!("../../../scripts/sign-update.ps1"), include_str!("../../../.github/workflows/release.yml"), include_str!("../../../scripts/winget-manifest.ps1"));
        for f in FILES {
            assert!(sign.contains(&format!("\"{f}\"")) && ci.contains(&format!("target/release/{f}")) && winget.contains(&format!("RelativeFilePath: {f}")), "{f}");
        }
        let count = |text: &str, what: &str| text.matches(what).count();
        assert_eq!([count(sign, ".exe\""), count(ci, "target/release/frog-"), count(winget, "RelativeFilePath: ")], [FILES.len(); 3]);
    }
}
