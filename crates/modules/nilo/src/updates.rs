//! Atualização do app na Dev: o aviso no topo da aba Geral e as linhas de Opções › Geral. Só mostra: quem consulta,
//! baixa e troca é o app (`Msg::Update` é tratada lá).
use crate::views_dev::{REGISTER_NOTE_MIN as NARROW, option_row};
use crate::{Msg, Nilo, SPIN};
use frog_devland_config::{UpdateMode, edit::Change};
use frog_devland_i18n::{fmt, t};
use frog_devland_ui::{self as ui, Look, icons, kit};
use iced::widget::{Row, Space, container};
use iced::{Alignment, Element, Length};

/// Por que a versão nova não entra sozinha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Manual {
    /// Só avisar foi a escolha: baixa se a pessoa pedir.
    Ask,
    /// Instalado pelo winget.
    Winget,
    /// Esta cópia não se troca (sem escrita na pasta, ou não é uma instalação): baixar à mão.
    Page,
}

/// Em que pé está.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum State {
    /// Nada consultado ainda.
    #[default]
    Idle,
    /// Consultando.
    Checking,
    /// Nada mais novo.
    Current,
    /// Há versão nova, sem baixar.
    Available(Manual),
    /// Baixando e conferindo.
    Downloading,
    /// Pronta: falta reiniciar.
    Ready,
    /// Passando a vez ao aplicador.
    Restarting,
    /// Há versão nova, mas ela já não deu certo nesta máquina.
    Broken,
    /// Um passo não deu (o motivo está no log).
    Failed(Step),
}

/// O passo que falhou.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Consultar.
    Check,
    /// Baixar e conferir.
    Download,
    /// Passar a vez ao aplicador.
    Swap,
    /// Gravar as tarefas antes de sair.
    Save,
}

impl Step {
    /// O que não deu e o pedido que tenta de novo.
    fn retry(self) -> (&'static str, Ask) {
        match self {
            Self::Check => (t!("Não deu para procurar", "Couldn't check"), Ask::Check),
            Self::Download => (t!("Não deu para baixar", "Couldn't download"), Ask::Download),
            Self::Swap => (t!("Não deu para trocar", "Couldn't switch"), Ask::Restart),
            Self::Save => (t!("Não deu para gravar as tarefas", "Couldn't save the tasks"), Ask::Restart),
        }
    }
}

/// O que a Dev mostra (preenchido pelo app).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Updates {
    /// A escolha na config.
    pub mode: UpdateMode,
    /// Em que pé está.
    pub state: State,
    /// Versão deste app.
    pub current: String,
    /// Versão nova (vazia = nenhuma).
    pub version: String,
    /// "Depois": o aviso some até a próxima abertura.
    pub later: bool,
    /// O comando do winget acabou de ser copiado.
    pub copied: bool,
}

/// Pedidos ao app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// Procurar agora.
    Check,
    /// Baixar a que foi encontrada.
    Download,
    /// Reiniciar na versão nova.
    Restart,
    /// Esconder o aviso.
    Later,
    /// Abrir a página das releases.
    Page,
    /// Copiar o comando do winget.
    CopyWinget,
}

/// Texto fixo, para entrar no meio da dica ([`WINGET`]).
macro_rules! winget {
    () => {
        "winget upgrade niloodev.FrogDevland"
    };
}

/// Comando para quem instalou pelo winget.
pub const WINGET: &str = winget!();

/// Nomes de [`UpdateMode::ALL`], na mesma ordem (Opções e assistente).
pub fn mode_labels() -> [&'static str; 3] {
    [t!("Desligado", "Off"), t!("Avisar", "Notify"), t!("Automático", "Automatic")]
}

impl Nilo {
    /// Aviso no topo da aba Geral: versão pronta, reiniciando, ou o reinício que não deu; some com "Depois".
    pub(crate) fn update_notice(&self, l: &Look) -> Option<Element<'_, Msg>> {
        let u = &self.updates;
        // Recuo do texto do título; a linha cresce se o texto quebrar numa ilha estreita.
        let inset = |e| Row::new().push(Space::new().width(0).height(24)).push(container(e).padding(iced::Padding { left: ui::LIST_LEAD + ui::PAD + ui::ROW_PAD, right: ui::ROW_PAD, ..iced::Padding::ZERO })).align_y(Alignment::Center).into();
        let buttons = |label: &'static str| {
            let ask = |a| Some(Msg::Update(a));
            let r = Row::new()
                .push(kit::action(l, icons::RESTART, label, ask(Ask::Restart), true).width(Length::Fill))
                .push(kit::action(l, icons::CLOSE, t!("Depois", "Later"), ask(Ask::Later), false).width(Length::Fill))
                .spacing(ui::GAP)
                .align_y(Alignment::Center);
            kit::line(r, ui::CONTROL_H + ui::GAP)
        };
        let title = |s: &'static str| kit::header(l, icons::PACKAGE, s, Some(kit::meta(l, u.version.as_str())), None);
        match u.state {
            State::Restarting => Some(kit::panel(l, title(t!("Reiniciando", "Restarting")), vec![inset(kit::busy(l, t!("Trocando de versão…", "Switching versions…"), self.phase(SPIN)))])),
            State::Ready if !u.later => {
                // Desligado: nada troca sem clique.
                let sub = if u.mode == UpdateMode::Off {
                    t!("Reinicie quando quiser para usar", "Restart whenever you like to use it")
                } else {
                    t!("Reinicie para usar, ou ela entra na próxima abertura", "Restart to use it, or it switches next time the app opens")
                };
                Some(kit::panel(l, title(t!("Versão nova pronta", "New version ready")), vec![inset(ui::caption(l, sub).into()), buttons(t!("Reiniciar", "Restart"))]))
            }
            State::Failed(s @ (Step::Swap | Step::Save)) if !u.later => {
                let why = ui::caption(l, t!("O app continua na versão de antes. O motivo está no log.", "The app is still on the previous version. The reason is in the log.")).color(l.critical());
                Some(kit::panel(l, title(s.retry().0), vec![inset(why.into()), buttons(t!("Tentar de novo", "Try again"))]))
            }
            _ => None,
        }
    }

    /// Linhas de Opções › Geral. Em ilha estreita, o controle vai para a linha de baixo.
    pub(crate) fn update_rows(&self, l: &Look) -> Vec<Element<'_, Msg>> {
        let u = &self.updates;
        let sel = UpdateMode::ALL.iter().position(|m| *m == u.mode).unwrap_or(0);
        let mode = kit::segmented(l, &mode_labels(), sel, |i| Msg::Options(crate::options::Msg::Set(Change::Updates(UpdateMode::ALL[i]))));
        let check = (t!("Procurar", "Check"), icons::REFRESH, Some(Ask::Check));
        let newer = || fmt(t!("{} disponível", "{} available"), &[&u.version]);
        let (note, (label, icon, ask)): (Element<'_, Msg>, _) = match &u.state {
            State::Idle => (ui::caption(l, u.current.as_str()).into(), check),
            State::Checking => (ui::caption(l, t!("Procurando…", "Checking…")).into(), (check.0, check.1, None)),
            State::Current => (kit::status(l, l.accent, fmt(t!("{} · em dia", "{} · up to date"), &[&u.current])), check),
            State::Downloading => (ui::caption(l, u.version.as_str()).into(), (t!("Baixando…", "Downloading…"), icons::PACKAGE, None)),
            State::Broken => (kit::status(l, l.caution(), fmt(t!("{} não deu certo aqui", "{} didn't work here"), &[&u.version])), (t!("Abrir página", "Open page"), icons::GLOBE, Some(Ask::Page))),
            State::Available(Manual::Winget) if u.copied => (kit::status(l, l.accent, newer()), (t!("Copiado", "Copied"), icons::CHECK, Some(Ask::CopyWinget))),
            State::Available(Manual::Ask) => (kit::status(l, l.accent, newer()), (t!("Baixar", "Download"), icons::PACKAGE, Some(Ask::Download))),
            State::Available(Manual::Page) => (kit::status(l, l.accent, newer()), (t!("Abrir página", "Open page"), icons::GLOBE, Some(Ask::Page))),
            State::Available(Manual::Winget) => (kit::tip(l, kit::status(l, l.accent, newer()), t!(concat!("Feche o app e cole num terminal: ", winget!(), ". A versão pode levar uns dias para chegar ao winget."), concat!("Close the app and paste into a terminal: ", winget!(), ". The version may take a few days to reach winget."))), (t!("Copiar", "Copy"), icons::COPY, Some(Ask::CopyWinget))),
            State::Ready => (kit::status(l, l.accent, fmt(t!("{} pronta", "{} ready"), &[&u.version])), (t!("Reiniciar", "Restart"), icons::RESTART, Some(Ask::Restart))),
            State::Restarting => (ui::caption(l, t!("Reiniciando…", "Restarting…")).into(), (t!("Reiniciar", "Restart"), icons::RESTART, None)),
            State::Failed(s) => {
                let (what, again) = s.retry();
                (kit::tip(l, kit::status(l, l.critical(), what), t!("O motivo está no log", "The reason is in the log")), (t!("Tentar de novo", "Try again"), icons::REFRESH, Some(again)))
            }
        };
        let button = kit::action(l, icon, label, ask.map(Msg::Update), false).width(kit::BUTTON_WIDE_W);
        let names = (t!("Versões novas", "New versions"), t!("Versão", "Version"));
        if self.width > 0.0 && self.width < NARROW {
            return vec![option_row(l, names.0, Space::new().into()), option_row(l, "", mode), option_row(l, names.1, note), option_row(l, "", button.into())];
        }
        let row = Row::new().push(note).push(button).spacing(ui::PAD).align_y(Alignment::Center);
        vec![option_row(l, names.0, mode), option_row(l, names.1, row.into())]
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_command_names_the_package_the_app_looks_for() {
        assert_eq!(super::WINGET.rsplit(' ').next(), Some(frog_devland_win::app::WINGET_ID));
    }
}
