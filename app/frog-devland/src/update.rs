//! Atualização pelo app (ADR 0008): consulta, download e a passagem para o aplicador, sempre na thread curta
//! `devland-update`. Consulta ao abrir, a pedido e, com o app aberto há dias, ao desbloquear a tela; sem timer.
use crate::{App, Msg, applog};
use frog_devland_config::UpdateMode;
use frog_devland_i18n::{fmt, t};
use iced::Task;
use nilo::updates::{Ask, Manual, State, Step};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};
use updater::{Blocked, Found, Source, Staged};

/// Repositório das releases.
const REPO: &str = "niloodev/frog-devland";
/// Com o app aberto, no máximo uma consulta sozinha por dia.
const EVERY: Duration = Duration::from_secs(24 * 3600);

/// O que o app guarda além do que a Dev mostra (`nilo.updates`).
#[derive(Debug, Default)]
pub struct Updater {
    /// Última consulta.
    last: Option<SystemTime>,
    /// Versão já avisada por toast nesta partida.
    told: String,
    found: Option<Box<Found>>,
    staged: Option<Box<Staged>>,
}

/// Resultado de cada passo.
#[derive(Debug, Clone)]
pub enum Event {
    /// Consulta: a release nova, se houver, e se esta cópia pode se trocar.
    Checked(Result<Option<Box<Found>>, String>, Result<(), Blocked>),
    /// Download conferido.
    Downloaded(Result<Box<Staged>, String>),
    /// O aplicador está esperando o app fechar.
    HandedOver(Result<(), String>),
    /// O "Copiado" já ficou o bastante.
    CopyShown,
    /// Tarefas gravadas: pode sair.
    Saved(Result<(), String>),
}

/// Versão deste exe (a de teste, só com a feature).
pub fn version() -> &'static str {
    #[cfg(feature = "test-update")]
    if let Some(v) = option_env!("DEVLAND_TEST_VERSION") {
        return v;
    }
    env!("CARGO_PKG_VERSION")
}

fn source() -> Source {
    #[cfg(feature = "test-update")]
    if let Some(d) = std::env::var_os("DEVLAND_UPDATE_DIR") {
        return Source::Dir(d.into());
    }
    Source::GitHub(REPO)
}

/// Só a instância do usuário procura versões (e a do teste de ponta a ponta); nunca nas capturas.
pub fn enabled() -> bool {
    (frog_devland_win::app::is_default() || cfg!(feature = "test-update")) && !crate::debug::active()
}

fn root() -> Result<PathBuf, String> {
    updater::root().ok_or_else(|| "sem pasta local".into())
}

/// `f` na thread `devland-update` (rede, disco, WinRT).
fn bg(f: impl FnOnce() -> Event + Send + 'static) -> Task<Msg> {
    crate::on_thread("devland-update", f, Msg::Update)
}

fn toast(title: &str, body: &str) {
    let _com = frog_devland_win::launch::com_sta();
    let _ = frog_devland_win::notify::show(title, body);
}

/// Na partida, com o mutex e antes da UI: fecha uma troca interrompida e passa a vez ao aplicador se há versão
/// pronta (baixada sozinha ou a pedido). `true` = esta cópia deve sair.
pub fn at_start(args: &[String], mode: UpdateMode) -> bool {
    if !enabled() {
        return false;
    }
    let has = |k: &str| args.iter().any(|a| a == k);
    // Teste: a versão nova que não abre.
    #[cfg(feature = "test-update")]
    if waiting_applier(args).is_some() && std::env::var_os("DEVLAND_TEST_BREAK").is_some() {
        return true;
    }
    // Quem nunca baixou nada para aqui, sem tocar na pasta do app.
    let Some(root) = root().ok().filter(|r| r.is_dir()) else { return false };
    // Aberto pelo aplicador, que ainda espera: a troca é dele.
    let fresh = has(updater::UPDATED_ARG);
    // Antes de conferir a pasta: uma queda no meio pode ter deixado um dos exes só como `.old`.
    if let Some(dir) = updater::app_dir().filter(|_| !fresh)
        && let Some(done) = updater::recover(&root, &dir, version())
    {
        applog::write_now("info", &format!("atualização: {done}"));
    }
    let Ok(dir) = updater::can_self_update() else { return false };
    if !fresh && !updater::interrupted(&root, &dir) {
        updater::sweep(&dir);
    }
    updater::clean(&root, version());
    if fresh || mode == UpdateMode::Off || has(updater::SKIP_ARG) {
        return false;
    }
    let Some(s) = updater::staged(&root, version()) else { return false };
    applog::write_now("info", &format!("atualização: instalando a {}", s.release.version));
    match updater::hand_over(&root, &s, &dir, &app_args(args), Duration::from_secs(5)) {
        Ok(()) => true,
        Err(e) => {
            applog::write_now("erro", &format!("atualização: {e}"));
            false
        }
    }
}

/// Os argumentos que seguem para o app reaberto: `--config` absoluto (a pasta atual de lá é outra). Puro.
fn app_args(args: &[String]) -> Vec<String> {
    let mut out = args.to_vec();
    if let Some(v) = out.iter().position(|a| a == "--config").and_then(|i| out.get_mut(i + 1))
        && let Ok(p) = std::path::absolute(&*v)
    {
        *v = p.to_string_lossy().into_owned();
    }
    out
}

/// O que a pessoa faz para ter a versão nova; `None` = baixa sozinho. Puro.
fn by_hand(can: Result<(), Blocked>, mode: UpdateMode) -> Option<Manual> {
    match can {
        Ok(()) if mode == UpdateMode::Auto => None,
        Ok(()) => Some(Manual::Ask),
        Err(Blocked::Winget) => Some(Manual::Winget),
        Err(Blocked::NotInstalled | Blocked::ReadOnly) => Some(Manual::Page),
    }
}

/// Nome do aviso ao aplicador (`--updated <nome>`), se foi ele que abriu esta cópia.
pub fn waiting_applier(args: &[String]) -> Option<&str> {
    args.iter().position(|a| a == updater::UPDATED_ARG).and_then(|i| args.get(i + 1)).map(String::as_str)
}

impl App {
    /// Na partida: a escolha vai à Dev, e a 1ª consulta sai. `skipped` = a troca falhou e esta é a versão de antes.
    pub fn start_updates(&mut self, skipped: bool) -> Task<Msg> {
        self.nilo.updates.mode = self.loaded.config.update_mode();
        self.nilo.updates.current = version().to_owned();
        // Sem nenhuma janela por abrir, o aviso ao aplicador sai já.
        if self.live.is_empty() {
            self.opened_after_update();
        }
        if skipped {
            self.tell(
                "skip",
                t!("A atualização não deu certo", "The update didn't work").to_owned(),
                fmt(t!("O Frog Devland continua na {}. O motivo está no log.", "Frog Devland is still on {}. The reason is in the log."), &[&version()]),
            );
        }
        if self.nilo.updates.mode == UpdateMode::Off { Task::none() } else { self.check_updates() }
    }

    /// Abriu: o aplicador pode dar a troca por certa.
    pub fn opened_after_update(&mut self) {
        if let Some(name) = self.applier.take()
            && !frog_devland_win::signal::Signal::raise(&name)
        {
            applog::write("aviso", "atualização: o aplicador não estava mais esperando");
        }
    }

    /// Config nova: a Dev mostra a escolha; ligar (ou passar a baixar) já procura.
    pub fn sync_update_mode(&mut self) -> Task<Msg> {
        let mode = self.loaded.config.update_mode();
        let before = std::mem::replace(&mut self.nilo.updates.mode, mode);
        if mode != before && mode != UpdateMode::Off && self.staged_none() { self.check_updates() } else { Task::none() }
    }

    fn staged_none(&self) -> bool {
        self.updater.staged.is_none()
    }

    fn busy_updating(&self) -> bool {
        matches!(self.nilo.updates.state, State::Checking | State::Downloading | State::Restarting)
    }

    /// Consulta agora.
    pub fn check_updates(&mut self) -> Task<Msg> {
        if !enabled() || self.busy_updating() {
            return Task::none();
        }
        self.updater.last = Some(SystemTime::now());
        self.nilo.updates.state = State::Checking;
        bg(|| {
            let found = root().and_then(|r| updater::check(&source(), &r, version()));
            Event::Checked(found.map(|f| f.map(Box::new)), updater::can_self_update().map(|_| ()))
        })
    }

    /// A tela voltou: consulta de novo se a última já tem um dia.
    pub fn check_if_stale(&mut self) -> Task<Msg> {
        let stale = self.updater.last.is_none_or(|t| t.elapsed().is_ok_and(|d| d >= EVERY));
        if self.loaded.config.update_mode() != UpdateMode::Off && stale && self.staged_none() { self.check_updates() } else { Task::none() }
    }

    fn download_update(&mut self) -> Task<Msg> {
        let Some(found) = self.updater.found.clone() else { return Task::none() };
        self.nilo.updates.state = State::Downloading;
        bg(move || Event::Downloaded(root().and_then(|r| updater::download(&source(), &r, &found)).map(Box::new)))
    }

    /// Pedido vindo da Dev.
    pub fn update_ask(&mut self, a: Ask) -> Task<Msg> {
        match a {
            Ask::Check => self.check_updates(),
            Ask::Download if !self.busy_updating() => self.download_update(),
            Ask::Later => {
                self.nilo.updates.later = true;
                Task::none()
            }
            Ask::Restart if !self.busy_updating() => {
                let Some(s) = self.updater.staged.clone() else { return Task::none() };
                self.nilo.updates.state = State::Restarting;
                bg(move || {
                    let args = app_args(&std::env::args().skip(1).collect::<Vec<_>>());
                    let dir = updater::can_self_update().map_err(|b| format!("esta cópia não se atualiza ({b:?})"));
                    Event::HandedOver(dir.and_then(|d| updater::hand_over(&root()?, &s, &d, &args, Duration::from_secs(15))))
                })
            }
            Ask::Page => {
                let _ = std::thread::Builder::new().name("devland-launch".into()).stack_size(256 * 1024).spawn(|| {
                    let _com = frog_devland_win::launch::com_sta();
                    if let Err(e) = frog_devland_win::launch::launch(&frog_devland_win::launch::Target::Web(format!("https://github.com/{REPO}/releases/latest"))) {
                        applog::write("erro", &format!("abrir a página das releases: {e}"));
                    }
                });
                Task::none()
            }
            Ask::CopyWinget => {
                self.nilo.updates.copied = true;
                let done = crate::on_thread("devland-wait", || std::thread::sleep(frog_devland_ui::COPIED_FOR), |()| Msg::Update(Event::CopyShown));
                Task::batch([iced::clipboard::write(nilo::updates::WINGET.to_owned()), done])
            }
            Ask::Download | Ask::Restart => Task::none(),
        }
    }

    /// O motivo cru vai ao log; a tela diz o que não deu.
    fn update_failed(&mut self, step: Step, e: &str) -> Task<Msg> {
        applog::write("erro", &format!("atualização ({step:?}): {e}"));
        self.nilo.updates.state = State::Failed(step);
        self.nilo.updates.later = false;
        Task::none()
    }

    /// Um toast por versão nova e por partida.
    fn tell(&mut self, version: &str, title: String, body: String) {
        if std::mem::replace(&mut self.updater.told, version.to_owned()) != version {
            let _ = std::thread::Builder::new().name("devland-launch".into()).stack_size(256 * 1024).spawn(move || toast(&title, &body));
        }
    }

    /// Um passo terminou.
    pub fn update_event(&mut self, e: Event) -> Task<Msg> {
        match e {
            Event::Checked(Err(e), _) => {
                // Sem rede agora: o próximo desbloqueio tenta de novo.
                self.updater.last = None;
                self.update_failed(Step::Check, &e)
            }
            Event::Checked(Ok(None), _) => {
                self.nilo.updates.state = State::Current;
                Task::none()
            }
            Event::Checked(Ok(Some(f)), can) => {
                let v = f.release.version.clone();
                applog::write("info", &format!("versão nova disponível: {v}"));
                self.nilo.updates.version.clone_from(&v);
                let failed = f.failed;
                self.updater.found = Some(f);
                if failed {
                    self.nilo.updates.state = State::Broken;
                    return Task::none();
                }
                let Some(how) = by_hand(can, self.loaded.config.update_mode()) else { return self.download_update() };
                let body = match how {
                    Manual::Ask => t!("Baixe em Dev › Opções › Geral", "Download it in Dev › Options › General").to_owned(),
                    Manual::Winget => nilo::updates::WINGET.to_owned(),
                    Manual::Page => fmt(t!("Baixe em github.com/{}/releases", "Download it from github.com/{}/releases"), &[&REPO]),
                };
                self.nilo.updates.state = State::Available(how);
                self.tell(&v, fmt(t!("Frog Devland {} disponível", "Frog Devland {} is available"), &[&v]), body);
                Task::none()
            }
            Event::Downloaded(Err(e)) => self.update_failed(Step::Download, &e),
            Event::Downloaded(Ok(s)) => {
                let v = s.release.version.clone();
                applog::write("info", &format!("versão {v} baixada e conferida"));
                self.updater.staged = Some(s);
                self.nilo.updates.later = false;
                self.nilo.updates.state = State::Ready;
                #[cfg(feature = "test-update")]
                if std::env::var_os("DEVLAND_TEST_RESTART").is_some() {
                    return self.update_ask(Ask::Restart);
                }
                self.tell(&v, fmt(t!("Frog Devland {} pronto", "Frog Devland {} is ready"), &[&v]), t!("Reinicie pela Dev › Geral quando quiser", "Restart from Dev › General whenever you like").to_owned());
                Task::none()
            }
            Event::HandedOver(Err(e)) => self.update_failed(Step::Swap, &e),
            // O aplicador espera o app fechar: antes, o que falta gravar das tarefas.
            Event::HandedOver(Ok(())) => match self.tasks.last_save() {
                Some(save) => bg(move || Event::Saved(save())),
                None => iced::exit(),
            },
            Event::Saved(Ok(())) => iced::exit(),
            // Não sai com tarefas por gravar: o aplicador desiste sozinho e a versão entra na próxima abertura.
            // A Task Land volta a marcar a mudança como não gravada.
            Event::Saved(Err(e)) => {
                let tasks = self.tasks.update(tasks::Msg::Saved(Err(e.clone()))).map(Msg::Tasks);
                Task::batch([tasks, self.update_failed(Step::Save, &e)])
            }
            Event::CopyShown => {
                self.nilo.updates.copied = false;
                Task::none()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn only_automatic_downloads_without_asking() {
        assert_eq!(by_hand(Ok(()), UpdateMode::Auto), None);
        // Desligado chega aqui pelo "Procurar".
        for m in [UpdateMode::Off, UpdateMode::Notify] {
            assert_eq!(by_hand(Ok(()), m), Some(Manual::Ask), "{m:?}");
        }
        for m in UpdateMode::ALL {
            assert_eq!(by_hand(Err(Blocked::Winget), m), Some(Manual::Winget), "quem troca é o winget");
            assert_eq!(by_hand(Err(Blocked::ReadOnly), m), Some(Manual::Page));
            assert_eq!(by_hand(Err(Blocked::NotInstalled), m), Some(Manual::Page));
        }
    }

    #[test]
    fn the_reopened_app_gets_an_absolute_config() {
        let out = app_args(&v(&["--config", "cfg", "--instance", "x"]));
        assert!(std::path::Path::new(&out[1]).is_absolute() && out[1].ends_with("cfg"), "{out:?}");
        assert_eq!(out[2..], v(&["--instance", "x"]));
        assert_eq!(app_args(&v(&["--config", r"C:\c"])), v(&["--config", r"C:\c"]));
        assert_eq!(app_args(&v(&["--config"])), v(&["--config"]), "sem valor");
        assert_eq!(waiting_applier(&v(&["--config", "c", updater::UPDATED_ARG, "aviso"])), Some("aviso"));
        assert_eq!(waiting_applier(&v(&[updater::UPDATED_ARG])), None);
    }
}
