//! Swamp Land (`module = "swamp"`): o Wooglet, sapinho de pixel que é a cara de um Claude Code headless
//! (I10). Núcleo puro (`sprite`, `mascot`, `proto`, `chat`, `home`) + processo (`session`) + ilha iced
//! (`island`, `view`, `scene`).

pub mod chat;
mod edges;
pub mod home;
mod island;
pub mod mascot;
pub mod proto;
mod scene;
mod selectable;
pub mod session;
pub mod sprite;
mod view;

pub use island::{Cfg, Msg, Swamp};

/// O sprite do Wooglet (fonte única: `sprites/wooglet.txt`, gerado pelas rodadas em `art/`).
pub const WOOGLET: &str = include_str!("../sprites/wooglet.txt");

impl mascot::Timeline for sprite::Sprite {
    fn frames(&self, anim: &str) -> Option<(&[u32], bool)> {
        let a = self.anim(anim)?;
        Some((a.durations.as_slice(), a.looped))
    }
}

#[cfg(test)]
mod tests {
    use crate::mascot::Mood;

    #[test]
    fn toda_animacao_pedida_existe_no_sprite() {
        let s = crate::sprite::parse(crate::WOOGLET).unwrap();
        let fixed = [
            "eye-open", "eye-closed", "eye-left", "ocioso", "ouvindo", "pensando", "trabalhando", "falando", "aprovacao", "erro", "erro-pose", "dormindo", "indo-dormir",
            "acordando", "terminou", "terminou-curto", "carinho", "sonolento", "mosca", "ribbit", "bolha", "cocar-olho", "espreguicar",
            // entradas e saídas (a fila do mascot)
            "ouvindo-entra", "ouvindo-sai", "pensando-entra", "pensando-sai", "trabalhando-entra", "trabalhando-sai", "aprovacao-entra",
            "aprovacao-sai", "falando-entra", "falando-sai", "erro-sai",
        ];
        for a in fixed.into_iter().chain(Mood::ALL.map(Mood::name)) {
            assert!(s.anim(a).is_some(), "falta a animação {a}");
        }
    }
}
