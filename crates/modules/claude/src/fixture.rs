//! Dados fixos e fictícios para as capturas do renderer (`debug-shot`): o mesmo passo dá os mesmos pixels.
//! Nada aqui lê disco nem o relógio; os horários saem de um "agora" congelado e são formatados em UTC.
use crate::data::{Alerts, SessionRow, Usage};
use crate::settings::Line;
use crate::{Claude, Place, STEPS, STEP_CONFIRM, Shown, WslSide};
use agents::Kind;
use claude_status::{Status, Window};
use frog_devland_i18n::t;
use std::path::PathBuf;

/// `AAAA-MM-DDTHH:MM:SSZ` → Unix (s); só com datas válidas escritas aqui.
fn ts(s: &str) -> i64 {
    crate::index::parse_ts(s).unwrap_or_default()
}

/// Sessão fictícia: `ago` = minutos antes do agora congelado.
struct Fake {
    id: &'static str,
    title: &'static str,
    project: &'static str,
    cwd: &'static str,
    model: &'static str,
    ago: i64,
    wsl: bool,
    live: Option<bool>,
    pinned: bool,
    kind: Kind,
}

/// ~6 sessões: 2 fixadas (uma do WSL), 1 aberta trabalhando, uma sem título, uma do Copilot e uma do opencode.
const SESSIONS: [Fake; 6] = [
    Fake { id: "3f2a9c1e-0b7d-4e21-9a55-1c0d8e6b7a01", title: "Checkout com Pix e cartão", project: "loja-web", cwd: r"C:\Users\dev\projects\loja-web", model: "Opus 5.5", ago: 180, wsl: false, live: None, pinned: true, kind: Kind::Claude },
    Fake { id: "8b41d07c-6e3f-4a92-b1c8-5d2e9f0a3b02", title: "Webhooks de estorno", project: "api-pagamentos", cwd: "/home/dev/projects/api-pagamentos", model: "Opus 5.5", ago: 1_220, wsl: true, live: None, pinned: true, kind: Kind::Claude },
    Fake { id: "c7e5a2b9-1d40-4f6e-8c3a-9b7f2e1d0c03", title: "Corrigir testes do carrinho", project: "loja-web", cwd: r"C:\Users\dev\projects\loja-web", model: "Opus 5.5", ago: 1, wsl: false, live: Some(true), pinned: false, kind: Kind::Claude },
    Fake { id: "1a9d6f3b-7c2e-4b85-a0d1-6e4c8b2f5d04", title: "Tela de login com biometria", project: "app-mobile", cwd: r"C:\Users\dev\projects\app-mobile", model: "", ago: 50, wsl: false, live: None, pinned: false, kind: Kind::Copilot },
    Fake { id: "ses_d5f979e14ffeQROKICbBOwN0av", title: "", project: "app-mobile", cwd: r"C:\Users\dev\projects\app-mobile", model: "", ago: 2_785, wsl: false, live: None, pinned: false, kind: Kind::Opencode },
    Fake { id: "5d0f7a2c-9b8e-4d16-b3f4-8c1e6a9d7f06", title: "Migrar banco para Postgres 17", project: "api-pagamentos", cwd: "/home/dev/projects/api-pagamentos", model: "Opus 5.5", ago: 7_450, wsl: true, live: None, pinned: false, kind: Kind::Claude },
];

impl Claude {
    /// Põe dados fixos e fictícios em tudo o que a tela lê, no passo atual do roteiro. Todo cenário é o
    /// `base` (limites 42% e 18%, 6 sessões). Idempotente; desliga as leituras e congela o relógio.
    pub fn fixture(&mut self, _scenario: &str) {
        // Terça, 10/03/2026, 14:30 UTC (horários formatados em UTC: o mesmo texto em qualquer fuso).
        let now = ts("2026-03-10T14:30:00Z");
        let step = self.step.min(STEPS - 1);
        self.frozen = Some(now);
        // Nada em curso nem pendente: sem leituras, despertadores, esqueleto ou "Ligando…".
        self.started = true;
        self.ready = true;
        self.has_claude = true;
        self.born = None;
        self.indexing = false;
        self.full = false;
        self.wsl_only = false;
        self.pending.clear();
        self.resummarize = false;
        self.wsl_transcript = None;
        self.scheduled = [None; 2];
        self.toggling = None;
        self.alerts = Alerts::default();
        self.errors = 0;
        self.error = None;
        self.confirm = step == STEP_CONFIRM;
        self.rename = None;
        self.plan = Some("Max 5x".into());
        self.wsl = None;
        // 5 h renova às 17:00 de hoje; a semana, sexta às 09:00.
        let (five, week) = if step == 3 { (86.0, 97.0) } else { (42.0, 18.0) };
        let status = Status {
            v: 1,
            at: now - 2 * 60,
            model: "Opus 5.5".into(),
            five_hour: Some(Window { pct: five, resets_at: ts("2026-03-10T17:00:00Z") }),
            seven_day: Some(Window { pct: week, resets_at: ts("2026-03-13T09:00:00Z") }),
            ..Status::default()
        };
        self.status = Some(status);
        self.line = Some(Ok(Line::Ours));
        let mut sessions: Vec<SessionRow> = SESSIONS
            .iter()
            .map(|f| SessionRow {
                id: f.id.into(),
                title: f.title.into(),
                original: f.title.into(),
                custom: String::new(),
                project: f.project.into(),
                cwd: PathBuf::from(f.cwd),
                model: f.model.into(),
                last: now - f.ago * 60,
                when: self.moment(now - f.ago * 60, now),
                wsl: f.wsl,
                live: f.live,
                pinned: f.pinned,
                kind: f.kind,
            })
            .collect();
        match step {
            // Renomeando a 2ª fixada.
            6 => self.rename = Some((SESSIONS[1].id.into(), "Estorno: rodar no staging antes".into())),
            // Status line de outro programa: o convite para ligar (e, no passo seguinte, a confirmação).
            1 | STEP_CONFIRM => self.line = Some(Ok(Line::Other("npx ccstatusline".into()))),
            // Limites altos (cor de nível) e o Claude Code do WSL ainda sem a status line.
            3 => self.wsl = Some(WslSide { home: PathBuf::from(r"\\wsl.localhost\Ubuntu\home\dev\.claude"), line: Ok(Line::None) }),
            // Primeiro uso: status line ligada, nenhuma resposta nem sessão ainda.
            4 => {
                self.status = None;
                sessions.clear();
            }
            // Erros: `settings.json` ilegível e uma ação das Sessões que falhou.
            5 => {
                self.line = Some(Err("expected `,` or `}` at line 12 column 3".into()));
                self.errors = 1;
                self.error = Some(Shown {
                    n: 1,
                    place: Place::Sessions,
                    title: t!("Não deu para retomar a sessão", "Couldn't resume the session"),
                    detail: t!("claude.exe não encontrado: informe o caminho em nilo.claude na config.", "claude.exe not found: set its path in nilo.claude in the config.").into(),
                });
            }
            _ => {}
        }
        let pins: Vec<String> = sessions.iter().filter(|s| s.pinned).map(|s| s.id.clone()).collect();
        *self.pins.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(pins);
        self.usage = Some(Usage { sessions, codex: None });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Msg;

    #[test]
    fn roteiro_fixo_e_idempotente() {
        let mut c = Claude::default();
        let _ = c.debug_step(0);
        c.fixture("base");
        let u = c.usage.clone().expect("sessões");
        assert_eq!((u.sessions.len(), u.sessions.iter().filter(|s| s.pinned).count(), u.sessions.iter().filter(|s| s.live.is_some()).count()), (6, 2, 1));
        assert!(!c.animating(), "nada animando");
        assert_eq!(u.sessions[2].when.map(crate::data::When::text).as_deref(), Some("14:29"));
        assert_eq!(c.when(c.status.as_ref().and_then(|s| s.five_hour).map_or(0, |w| w.resets_at), c.now()), "17:00");
        c.fixture("outro");
        assert_eq!(c.usage.as_ref(), Some(&u), "mesmo resultado (cenário desconhecido = base)");
        // Dado vivo atrasado não muda a tela.
        let _ = c.update(Msg::Plan(Some("Pro".into())));
        assert_eq!(c.plan.as_deref(), Some("Max 5x"));
        for i in 0..c.debug_steps() + 2 {
            let _ = c.debug_step(i);
            assert!(c.fixed() && !c.animating(), "passo {i}");
        }
        assert!(c.error.is_none() && c.rename.is_some() && c.usage.as_ref().is_some_and(|u| u.sessions.len() == 6), "último passo: renomear");
    }
}
