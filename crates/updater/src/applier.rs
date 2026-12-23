//! O aplicador: o exe **novo**, aberto da pasta de preparo com `--apply-update`, troca os arquivos depois que o app
//! fecha e reabre o app. Sem UI. O app só sai quando o aplicador diz que está vivo; o aplicador só termina quando
//! o app novo diz que abriu (senão volta a versão antiga).
use crate::stage::Staged;
use crate::{FILES, swap};
use frog_devland_win::instance::{Acquired, acquire};
use frog_devland_win::signal::{Signal, Woke, wait_pid};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

/// `--apply-update <pid> <aviso> <pasta do app> [args do app]` (contrato entre versões: não mudar).
pub const APPLY_ARG: &str = "--apply-update";
/// `--updated <aviso>`: aberto pelo aplicador; avisar quando a UI estiver no ar.
pub const UPDATED_ARG: &str = "--updated";
/// `--skip-update`: aberto depois de uma troca que falhou; não tentar de novo nesta partida.
pub const SKIP_ARG: &str = "--skip-update";

/// Prazo para o app antigo fechar e para o novo abrir.
const PATIENCE: Duration = Duration::from_secs(60);

/// É o modo aplicador?
pub fn is_applier(args: &[String]) -> bool {
    args.first().is_some_and(|a| a == APPLY_ARG)
}

/// `(pid, aviso, pasta, argumentos do app)`.
pub fn apply_args(args: &[String]) -> Option<(u32, &str, &Path, &[String])> {
    match args {
        [k, pid, signal, dir, rest @ ..] if k == APPLY_ARG => Some((pid.parse().ok()?, signal, Path::new(dir), rest)),
        _ => None,
    }
}

/// Os argumentos do app sem os da atualização (o que passa adiante numa reabertura).
pub fn own_args(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            UPDATED_ARG => drop(it.next()),
            SKIP_ARG => {}
            _ => out.push(a.clone()),
        }
    }
    out
}

fn signal_name() -> Result<String, String> {
    frog_devland_win::system::random_hex(16).map(|r| format!("devland-update-{r}")).ok_or_else(|| "sem gerador aleatório".into())
}

fn command(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    // Nunca na pasta do app nem na de preparo (ficariam presas).
    if let Some(d) = frog_devland_win::system::user_profile() {
        c.current_dir(d);
    }
    c
}

/// Passa a vez ao aplicador e espera ele dar sinal de vida. `Ok` = feche o app já. `args` = os do app agora;
/// `limit` = quanto esperar. Falhou: conta, e na 3ª seguida desiste da versão (não atrasa toda abertura).
pub fn hand_over(root: &Path, s: &Staged, dir: &Path, args: &[String], limit: Duration) -> Result<(), String> {
    start(s, dir, args, limit).inspect_err(|_| swap::count_failure(root, &s.release.version))
}

fn start(s: &Staged, dir: &Path, args: &[String], limit: Duration) -> Result<(), String> {
    s.verify()?;
    let name = signal_name()?;
    let alive = Signal::create(&name)?;
    let mut child = command(&s.bin(FILES[0])).arg(APPLY_ARG).arg(std::process::id().to_string()).arg(&name).arg(dir).args(own_args(args)).spawn().map_err(|e| e.to_string())?;
    match alive.wait_or_exit(&child, limit) {
        Woke::Signaled => Ok(()),
        w => {
            let _ = child.kill();
            let _ = child.wait();
            Err(if w == Woke::Exited { "o aplicador fechou antes da hora".into() } else { "o aplicador não respondeu".into() })
        }
    }
}

/// O aplicador inteiro (a instância já foi definida pelos argumentos). `log` grava na hora.
pub fn run(args: &[String], log: impl Fn(&str, &str)) {
    let Some((pid, signal, dir, rest)) = apply_args(args) else { return log("erro", "atualização: argumentos inválidos") };
    let Some(root) = crate::root() else { return log("erro", "atualização: sem pasta local") };
    // Este exe está em `update\<versão>\bin`: a versão vem do manifesto assinado ao lado, não dos argumentos.
    let here = frog_devland_win::app::exe().ok().and_then(|e| e.parent()?.parent().map(Path::to_path_buf));
    let staged = match here.filter(|d| d.starts_with(&root)).ok_or_else(|| "fora da pasta de preparo".to_owned()).and_then(|d| Staged::load(&d)) {
        Ok(s) => s,
        Err(e) => return log("erro", &format!("atualização: {e}")),
    };
    if !dir.is_absolute() || !FILES.iter().all(|f| dir.join(f).is_file()) {
        return log("erro", "atualização: a pasta do app não está completa");
    }
    let v = staged.release.version.clone();
    if !Signal::raise(signal) {
        return log("aviso", "atualização: o app desistiu de esperar");
    }
    if !wait_pid(pid, PATIENCE) {
        return log("erro", &format!("atualização para a {v}: o app não fechou; fica para a próxima abertura"));
    }
    let app = dir.join(FILES[0]);
    let old = |why: &str| {
        log("erro", &format!("atualização para a {v}: {why}"));
        if let Err(e) = command(&app).args(rest).arg(SKIP_ARG).spawn() {
            log("erro", &format!("atualização: não deu para reabrir o app: {e}"));
        }
    };
    // Com o mutex, uma cópia aberta agora pelo usuário sai em vez de rodar no meio da troca.
    let lock = match acquire(frog_devland_win::app::mutex_name()) {
        Acquired::Mine(l) => l,
        Acquired::Taken => return log("aviso", "atualização: outra cópia abriu antes; fica para a próxima abertura"),
        Acquired::Failed(e) => return old(&e.to_string()),
    };
    if let Err(e) = swap::apply(&root, &staged, dir) {
        swap::count_failure(&root, &v);
        drop(lock);
        return old(&format!("nada mudou ({e})"));
    }
    log("info", &format!("atualização: exes da {v} no lugar; abrindo"));
    let opened = signal_name().and_then(|n| Signal::create(&n).map(|s| (n, s)));
    // Solto só agora: o app novo precisa dele.
    drop(lock);
    let woke = opened.and_then(|(n, s)| {
        let mut child = command(&app).args(rest).arg(UPDATED_ARG).arg(&n).spawn().map_err(|e| e.to_string())?;
        match s.wait_or_exit(&child, PATIENCE) {
            Woke::Signaled => Ok(()),
            // Saiu porque outra cópia (da versão nova, aberta pela pessoa neste instante) já tem o mutex: deu certo.
            Woke::Exited if matches!(acquire(frog_devland_win::app::mutex_name()), Acquired::Taken) => Ok(()),
            w => {
                let _ = child.kill();
                let _ = child.wait();
                Err(if w == Woke::Exited { "a versão nova fechou ao abrir".to_owned() } else { "a versão nova não abriu a tempo".to_owned() })
            }
        }
    });
    match woke {
        Ok(()) => {
            swap::confirm(&root);
            log("info", &format!("atualizado para a {v}"));
        }
        Err(e) => {
            let back = swap::reject(&root, dir, &v);
            old(&format!("{e}; {}", back.map_or_else(|b| format!("volta incompleta ({b})"), |()| "a anterior voltou".into())));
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
    fn applier_args() {
        let a = v(&[APPLY_ARG, "42", "aviso", r"C:\app", "--config", r"C:\c"]);
        assert!(is_applier(&a));
        let (pid, s, dir, rest) = apply_args(&a).unwrap();
        assert_eq!((pid, s, dir, rest), (42, "aviso", Path::new(r"C:\app"), &v(&["--config", r"C:\c"])[..]));
        assert!(apply_args(&v(&[APPLY_ARG, "x", "a", "b"])).is_none() && apply_args(&v(&[APPLY_ARG, "1"])).is_none());
        assert!(!is_applier(&v(&["--config", APPLY_ARG])), "só como 1º argumento");
    }

    #[test]
    fn reopening_keeps_only_the_app_args() {
        assert_eq!(own_args(&v(&["--config", "c", UPDATED_ARG, "aviso", SKIP_ARG, "--instance", "x"])), v(&["--config", "c", "--instance", "x"]));
        assert_eq!(own_args(&v(&[UPDATED_ARG])), v(&[]));
    }
}
