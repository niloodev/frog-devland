//! Alvos do "segure para…" da Dev (desligar, parar ou limpar). O botão e o progresso são do
//! `frog_devland_ui::hold` (compartilhado com a Swamp Land).
pub use frog_devland_ui::hold::{framed, icon, wide};
/// O que será desligado, parado ou limpo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A VM do WSL (`wsl --shutdown`).
    Wsl,
    /// Container Docker (ID completo).
    Container(String),
    /// Emulador Android (serial `emulator-<porta>`).
    Emulator(String),
    /// Processo do Windows dono de uma porta (PID).
    Process(u32),
    /// Projeto do compose (parar todos os containers dele).
    Project(String),
    /// Limpar os caches (aba Limpeza).
    Caches,
    /// Um cache de pacotes já medido (posição em `cleanup::PACKS`).
    Pack(usize),
    /// Limpar imagens soltas e, fora do Podman, o cache de build.
    Prune,
    /// Wipe de um emulador (nome do AVD).
    Wipe(String),
    /// Encerrar todos os processos de um executável (aba Processos; nome do `.exe`).
    Group(String),
    /// Parar um serviço do Windows (nome interno).
    Service(String),
}

/// Segurando um alvo da Dev.
pub type Hold = frog_devland_ui::hold::Hold<Target>;

/// Progresso de `t` se for o alvo segurado (0 se não).
pub fn progress(h: Option<&Hold>, t: &Target) -> f32 {
    frog_devland_ui::hold::progress(h, t)
}
