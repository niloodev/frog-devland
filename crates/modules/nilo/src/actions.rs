//! Ações e leituras fora da UI: threads curtas, sempre argv com `.exe` absoluto (nunca shell). Terminais
//! por um lançador só ([`open_terminal`]): aba do Windows Terminal ou console próprio.
use crate::docker::Cmd;
use agents::session_id_ok;
use frog_devland_env::Terminal;
use frog_devland_i18n::{fmt, t};
use frog_devland_win::launch::{self, Target};
use iced::Task;
use std::path::{Path, PathBuf};

/// Roda `f` numa thread curta (criar processo e ShellExecute podem bloquear).
fn spawn(f: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().name("devland-launch".into()).stack_size(256 * 1024).spawn(f);
}

/// Resultado de `f` (I/O) calculado numa thread curta, como `Task` (a thread só nasce quando o iced
/// executa a tarefa).
pub fn bg<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Task<T> {
    Task::future(async move {
        let (tx, rx) = iced::futures::channel::oneshot::channel();
        let ok = std::thread::Builder::new().name("devland-io".into()).stack_size(256 * 1024).spawn(move || {
            let _ = tx.send(f());
        });
        if ok.is_err() {
            return None;
        }
        rx.await.ok()
    })
    .then(|r| r.map_or_else(Task::none, Task::done))
}

/// Abre o alvo via ShellExecute (com COM STA na thread).
fn open(t: Target, what: &'static str) {
    spawn(move || {
        let _com = launch::com_sta();
        if let Err(e) = launch::launch(&t) {
            eprintln!("[frog-devland] {what}: {e}");
        }
    });
}

/// `System32\wsl.exe`.
pub fn wsl_exe() -> Option<PathBuf> {
    frog_devland_win::system::windows_dir().map(|d| d.join(r"System32\wsl.exe"))
}

/// Prazo das consultas curtas ao `wsl.exe`: com o WSL travado, quem espera (ex.: as sessões do Agent Land) segue.
const WSL_LIMIT: std::time::Duration = std::time::Duration::from_secs(5);

/// A distro está rodando (`wsl --list --running --quiet`, que não liga nada). `None` = o `wsl` não respondeu
/// em [`WSL_LIMIT`]. Bloqueia: fora da UI.
pub fn distro_running_checked(distro: &str) -> Option<bool> {
    let wsl = wsl_exe()?;
    let (_, out, _) = launch::output_timeout(&wsl, &["--list", "--running", "--quiet"], 64 * 1024, Some(WSL_LIMIT)).ok()?;
    Some(running_in(&crate::docker::decode(&out), distro))
}

/// `$HOME` do usuário padrão da distro (`wsl -d <distro> --exec printenv HOME`). Só chamar com a distro
/// rodando (o comando a ligaria). Bloqueia: fora da UI.
pub fn wsl_home(distro: &str) -> Option<String> {
    let wsl = wsl_exe()?;
    let (ok, out, _) = launch::output_timeout(&wsl, &["-d", distro, "--exec", "printenv", "HOME"], 4096, Some(WSL_LIMIT)).ok()?;
    let h = String::from_utf8(out).ok()?.trim().to_owned();
    let safe = h.starts_with('/') && h.len() <= 256 && !h.split('/').any(|p| p == "..") && !h.chars().any(|c| c.is_control() || c.is_whitespace() || matches!(c, '\\' | ':' | '"' | '\''));
    (ok && safe).then_some(h)
}

/// `distro` aparece na saída do `wsl --list --quiet`. Puro.
fn running_in(list: &str, distro: &str) -> bool {
    list.lines().any(|l| l.trim().trim_matches('\u{feff}').eq_ignore_ascii_case(distro))
}

/// `wt.exe`: alias oficial em `%LOCALAPPDATA%\Microsoft\WindowsApps` (pasta pela API), se existir. Bloqueia.
fn wt_exe() -> Option<PathBuf> {
    frog_devland_win::system::local_app_data().map(|d| d.join(r"Microsoft\WindowsApps\wt.exe")).filter(|p| p.is_file())
}

/// `[dev] terminal` da config (0 = auto, 1 = wt, 2 = console), para quem abre terminal fora da ilha (Claude Land).
static TERMINAL_PREF: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Guarda o `[dev] terminal` (a cada config).
pub(crate) fn set_terminal_pref(cfg: &str) {
    let v = match cfg {
        "wt" => 1,
        "console" => 2,
        _ => 0,
    };
    TERMINAL_PREF.store(v, std::sync::atomic::Ordering::Relaxed);
}

/// Terminal de agora: a config guardada e o `wt.exe` que existir. Bloqueia (disco): fora da UI.
fn terminal_now() -> Terminal {
    let pref = match TERMINAL_PREF.load(std::sync::atomic::Ordering::Relaxed) {
        1 => "wt",
        2 => "console",
        _ => "auto",
    };
    frog_devland_env::terminal(pref, wt_exe().as_deref())
}

/// O que abrir num terminal: `exe args…` (ou só o perfil do WT, que roda o próprio comando), na pasta,
/// com título (só no WT) e o perfil do WT (vazio = padrão).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Run {
    /// Programa (`.exe` local); `None` = só o perfil do WT.
    pub exe: Option<PathBuf>,
    /// Argumentos.
    pub args: Vec<String>,
    /// Pasta inicial.
    pub dir: Option<PathBuf>,
    /// Título da aba (só WT).
    pub title: Option<String>,
    /// Perfil do WT (aparência; vazio = padrão).
    pub profile: String,
}

/// Texto que pode ir para a linha do `wt`: sem `;` (separa subcomandos), `"` (o `wt` remonta a linha do
/// filho) nem controle. Puro.
fn wt_safe(s: &str) -> bool {
    !s.contains([';', '"']) && !s.chars().any(char::is_control)
}

/// Argumentos do `wt new-tab [-p perfil] [--title t] [-d pasta] [exe args…]`. `None` se algo não for seguro
/// para o `wt`. Título sem `-` no início (viraria opção). Puro.
pub(crate) fn wt_args(r: &Run) -> Option<Vec<String>> {
    let mut a = vec!["new-tab".to_owned()];
    if !r.profile.is_empty() {
        a.extend(["-p".to_owned(), r.profile.clone()]);
    }
    if let Some(t) = &r.title {
        let t: String = t.chars().filter(|c| *c != ';' && *c != '"' && !c.is_control()).take(60).collect::<String>().trim_start_matches(['-', ' ']).to_owned();
        if !t.trim().is_empty() {
            a.extend(["--title".to_owned(), t]);
        }
    }
    if let Some(d) = &r.dir {
        a.extend(["-d".to_owned(), d.to_string_lossy().into_owned()]);
    }
    if let Some(e) = &r.exe {
        a.push(e.to_string_lossy().into_owned());
    }
    a.extend(r.args.iter().cloned());
    a.iter().all(|s| wt_safe(s)).then_some(a)
}

/// `CREATE_NEW_CONSOLE`: o filho ganha um console próprio (sem o Windows Terminal).
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

/// Console novo rodando `exe args…` na pasta `dir` (sem ela, a do usuário: a do app ficaria presa), sem shell (só monta; não executa). Puro.
pub(crate) fn console_command(exe: &Path, args: &[String], dir: Option<&Path>) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new(exe);
    c.args(args).creation_flags(CREATE_NEW_CONSOLE);
    if let Some(d) = dir.or(frog_devland_win::system::user_profile()) {
        c.current_dir(d);
    }
    c
}

/// `.exe` absoluto e local, sem `;`. Puro.
fn exe_ok(p: &Path) -> bool {
    frog_devland_env::local_path(p) && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) && !p.to_string_lossy().contains(';')
}

/// Nome curto do programa (mensagem de erro).
fn short(p: &Path) -> String {
    p.file_name().map_or_else(|| p.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned())
}

/// Abre `r` no terminal `t`: aba nova do WT ou console próprio. Erro = texto para a tela. Bloqueia
/// (ShellExecute/CreateProcess): fora da UI.
pub(crate) fn open_terminal(t: &Terminal, r: &Run) -> Result<(), String> {
    if let Some(e) = &r.exe
        && !(exe_ok(e) && e.is_file())
    {
        return Err(fmt(t!("{} não encontrado", "{} not found"), &[&short(e)]));
    }
    if r.dir.as_ref().is_some_and(|d| !d.is_absolute()) || r.args.iter().any(|a| a.chars().any(|c| c == '\0')) {
        return Err(t!("pasta ou argumento inválido", "invalid folder or argument").into());
    }
    match t {
        Terminal::Wt(wt) => {
            let args = wt_args(r).ok_or(t!("caminho ou nome com ; ou aspas", "path or name with ; or quotes"))?;
            let _com = launch::com_sta();
            launch::launch(&Target::Exe(wt.clone(), args)).map_err(|e| fmt(t!("Windows Terminal: {}", "Windows Terminal: {}"), &[&e.message()]))
        }
        Terminal::Console => {
            let exe = r.exe.as_deref().ok_or(t!("Windows Terminal não encontrado", "Windows Terminal not found"))?;
            // O filho segue sozinho (soltar o `Child` não o encerra).
            console_command(exe, &r.args, r.dir.as_deref()).spawn().map(drop).map_err(|e| fmt(t!("Não deu para abrir {}: {}", "Couldn't open {}: {}"), &[&short(exe), &e]))
        }
    }
}

/// Abre um `.exe` com argumentos (ShellExecute) e devolve o resultado. Bloqueia: fora da UI.
pub(crate) fn open_exe(path: &Path, args: Vec<String>) -> Result<(), String> {
    if !(exe_ok(path) && path.is_file()) {
        return Err(fmt(t!("{} não encontrado", "{} not found"), &[&short(path)]));
    }
    let _com = launch::com_sta();
    launch::launch(&Target::Exe(path.to_path_buf(), args)).map_err(|e| fmt(t!("Não deu para abrir {}: {}", "Couldn't open {}: {}"), &[&short(path), &e.message()]))
}

/// Distro que pode virar argumento (`wsl -d`): letras, dígitos, `._-`, sem `-` no início. Puro.
pub(crate) fn distro_ok(d: &str) -> bool {
    !d.is_empty() && !d.starts_with('-') && d.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// `wsl.exe -d <distro> --cd <pasta Linux | ~>` para o lançador, no perfil `profile`. `None` com distro ou
/// pasta inválidas. Puro.
pub(crate) fn wsl_run(wsl: &Path, distro: &str, dir: Option<&str>, profile: &str) -> Option<Run> {
    if !distro_ok(distro) || dir.is_some_and(|d| !d.starts_with('/') || !wt_safe(d)) {
        return None;
    }
    let args = ["-d", distro, "--cd", dir.unwrap_or("~")].map(str::to_owned).to_vec();
    Some(Run { exe: Some(wsl.to_path_buf()), args, profile: profile.to_owned(), ..Run::default() })
}

/// O `mintty.exe` do MSYS2 (bash de login no ambiente MSYS) ou do Cygwin (shell de login), como o atalho de cada um.
/// Bloqueia: fora da UI.
pub(crate) fn open_mintty(mintty: &Path, cygwin: bool) -> Result<(), String> {
    if !(exe_ok(mintty) && mintty.is_file()) {
        return Err(fmt(t!("{} não encontrado", "{} not found"), &[&short(mintty)]));
    }
    let mut c = std::process::Command::new(mintty);
    if cygwin {
        c.args(["-i", "/Cygwin-Terminal.ico", "-"]);
    } else {
        c.args(["-t", "MSYS2", "/usr/bin/bash", "--login"]).env("MSYSTEM", "MSYS");
    }
    c.env_remove("CHERE_INVOKING");
    if let Some(d) = frog_devland_win::system::user_profile() {
        c.current_dir(d);
    }
    c.spawn().map(drop).map_err(|e| fmt(t!("Não deu para abrir {}: {}", "Couldn't open {}: {}"), &[&short(mintty), &e]))
}

/// `claude.exe`: `nilo.claude` (se preenchido) ou o que `frog_devland_env::claude_exe` achar (PATH,
/// `~\.local\bin`, WinGet, `~/.local/bin` do MSYS2). Bloqueia (disco): fora da UI.
pub fn claude_exe(cfg: &str) -> Option<PathBuf> {
    if !cfg.is_empty() {
        return Some(PathBuf::from(cfg)).filter(|p| exe_ok(p) && p.is_file());
    }
    frog_devland_env::claude_exe()
}

/// `codex.exe`: `[agents] codex` (se preenchido) ou o detectado. Bloqueia (disco): fora da UI.
pub fn codex_exe(cfg: &str) -> Option<PathBuf> {
    if !cfg.is_empty() {
        return Some(PathBuf::from(cfg)).filter(|p| exe_ok(p) && p.is_file());
    }
    frog_devland_env::codex_exe()
}

/// Claude Code no terminal `t` na pasta `dir`, já rodando a skill `/limpeza-pc`. Bloqueia: fora da UI.
pub fn claude_cleanup(t: &Terminal, claude: PathBuf, dir: PathBuf) -> Result<(), String> {
    // Sem UNC (o Claude leria `.claude/` remoto); pasta existente.
    if !frog_devland_env::local_path(&dir) || !dir.is_dir() {
        return Err(t!("caminho inválido", "invalid path").into());
    }
    open_terminal(t, &Run { exe: Some(claude), args: vec!["/limpeza-pc".into()], dir: Some(dir), title: Some(t!("Limpeza", "Cleanup").into()), profile: String::new() })
}

/// Retoma a sessão `id` do Claude Code numa aba do Windows Terminal (ou console, pelo `[dev] terminal`) na
/// pasta `dir` (`--resume`). `id` = UUID da sessão (hex e `-`); título só exibição. Bloqueia: fora da UI.
pub fn claude_resume(claude: PathBuf, dir: PathBuf, id: &str, title: &str) -> Result<(), String> {
    let local = frog_devland_env::local_path;
    if !session_id_ok(id) || !local(&dir) || !local(&claude) || !dir.is_dir() {
        return Err(t!("sessão ou pasta inválida", "invalid session or folder").into());
    }
    let title = if title.trim().is_empty() { "Claude" } else { title };
    open_terminal(&terminal_now(), &Run { exe: Some(claude), args: agents::resume_args(agents::Kind::Claude, id), dir: Some(dir), title: Some(title.into()), profile: String::new() })
}

/// Retoma a sessão `id` do Codex (`codex resume <id>`) no terminal, na pasta `dir`. Bloqueia: fora da UI.
pub fn codex_resume(codex: PathBuf, dir: PathBuf, id: &str, title: &str) -> Result<(), String> {
    let local = frog_devland_env::local_path;
    if !session_id_ok(id) || !local(&dir) || !local(&codex) || !dir.is_dir() {
        return Err(t!("sessão ou pasta inválida", "invalid session or folder").into());
    }
    let title = if title.trim().is_empty() { "Codex" } else { title };
    open_terminal(&terminal_now(), &Run { exe: Some(codex), args: agents::resume_args(agents::Kind::Codex, id), dir: Some(dir), title: Some(title.into()), profile: String::new() })
}

/// Retoma a sessão `id` de um agente do WSL: `wsl -d <distro> --cd <dir>` rodando `claude --resume <id>` ou
/// `codex resume <id>` (`agents::wsl::resume_script`), no perfil `profile` do WT (ou console). Bloqueia: fora da UI.
pub fn agent_resume_wsl(kind: agents::Kind, profile: &str, distro: &str, dir: &str, id: &str) -> Result<(), String> {
    let wsl = wsl_exe().ok_or(t!("wsl.exe não encontrado", "wsl.exe not found"))?;
    let mut r = wsl_run(&wsl, distro, Some(dir), profile).filter(|_| session_id_ok(id)).ok_or(t!("sessão, distro ou pasta inválida", "invalid session, distro or folder"))?;
    // O id já foi validado (só hex e `-`): não há como virar outro comando. `--exec`: sem o shell do meio, que expandiria o `$`.
    r.args.extend(["--exec".into(), "bash".into(), "-lc".into(), agents::wsl::resume_script(kind, id)]);
    open_terminal(&terminal_now(), &r)
}

/// A distro (rodando, conferida por quem chama) para o `agents::wsl`; `home` = o `~` dela em UNC.
pub fn agents_distro(distro: &str, home: PathBuf) -> Option<agents::wsl::Distro> {
    Some(agents::wsl::Distro { wsl: wsl_exe().filter(|_| distro_ok(distro))?, name: distro.to_owned(), home, running: |d| distro_running_checked(d) == Some(true) })
}

/// `wsl.exe --shutdown` (sem janela).
pub fn shutdown_wsl() {
    run_hidden(wsl_exe(), vec!["--shutdown".into()], "wsl --shutdown");
}

fn run_hidden(exe: Option<PathBuf>, args: Vec<String>, what: &'static str) {
    let Some(exe) = exe else { return };
    spawn(move || {
        let a: Vec<&str> = args.iter().map(String::as_str).collect();
        if let Err(e) = launch::run_hidden(&exe, &a) {
            eprintln!("[frog-devland] {what}: {e}");
        }
    });
}

/// ID de container: 12–64 hex.
pub fn valid_container_id(id: &str) -> bool {
    (12..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Nome de projeto do compose: minúsculas, dígitos, `-_` (1–64).
pub fn valid_project(p: &str) -> bool {
    (1..=64).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_".contains(&b)) && !p.starts_with('-')
}

/// Roda o motor de containers sem janela, se der para chamar sem ligar nada ([`Cmd::awake`]).
fn run_engine(cmd: &Cmd, args: &[&str]) {
    let (cmd, args) = (cmd.clone(), cmd.argv(args));
    spawn(move || {
        if !cmd.awake() {
            return;
        }
        if let Err(e) = launch::run_hidden(&cmd.exe, &args.iter().map(String::as_str).collect::<Vec<_>>()) {
            eprintln!("[frog-devland] {}: {e}", cmd.engine.name());
        }
    });
}

/// `docker start|restart <id>` (sem janela).
pub fn docker_container(cmd: &Cmd, verb: &'static str, id: &str) {
    if valid_container_id(id) && matches!(verb, "start" | "restart") {
        run_engine(cmd, &[verb, id]);
    }
}

/// `start`/`stop` num projeto do compose: `docker compose -p <projeto>` (não precisa do arquivo) ou, nos motores em
/// que o compose é um programa à parte, pelos IDs dos containers com o rótulo dele.
pub fn compose(cmd: &Cmd, project: &str, verb: &'static str) {
    if !valid_project(project) || !matches!(verb, "start" | "stop") {
        return;
    }
    if cmd.engine == frog_devland_env::Engine::Docker {
        run_engine(cmd, &["compose", "-p", project, verb]);
        return;
    }
    let (cmd, label) = (cmd.clone(), format!("label=com.docker.compose.project={project}"));
    spawn(move || {
        if !cmd.awake() {
            return;
        }
        let limit = Some(std::time::Duration::from_secs(30));
        let out = launch::output_timeout(&cmd.exe, &["ps", "-aq", "--no-trunc", "--filter", &label], 256 * 1024, limit);
        let ids = out.map(|(_, o, _)| crate::docker::decode(&o)).unwrap_or_default();
        let ids = ids.lines().map(str::trim).filter(|i| valid_container_id(i));
        let args: Vec<&str> = std::iter::once(verb).chain(ids).collect();
        if args.len() > 1
            && let Err(e) = launch::run_hidden(&cmd.exe, &args)
        {
            eprintln!("[frog-devland] {}: {e}", cmd.engine.name());
        }
    });
}

/// `docker logs -f` do container no terminal `t` (título = nome). Bloqueia: fora da UI.
pub fn docker_logs(t: &Terminal, cmd: &Cmd, id: &str, name: &str) -> Result<(), String> {
    if !valid_container_id(id) {
        return Err(t!("container inválido", "invalid container").into());
    }
    if !cmd.awake() {
        return Err(fmt(t!("{} parado", "{} stopped"), &[&cmd.engine.name()]));
    }
    // Título só com nome no padrão do Docker; senão o ID curto.
    let ok = !name.is_empty() && name.len() <= 128 && name.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b));
    let name = if ok { name } else { &id[..12] };
    let args = cmd.argv(&["logs", "-f", "--tail", "200", id]);
    open_terminal(t, &Run { exe: Some(cmd.exe.clone()), args, title: Some(format!("logs: {name}")), ..Run::default() })
}

/// `docker stop <id>` (sem janela).
pub fn docker_stop(cmd: &Cmd, id: &str) {
    if valid_container_id(id) {
        run_engine(cmd, &["stop", id]);
    }
}

/// Nome de AVD: letras, dígitos, `._-` (1–128), começa com letra/dígito.
pub fn valid_avd(name: &str) -> bool {
    (1..=128).contains(&name.len()) && name.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// Serial de emulador (`emulator-<porta>`).
pub fn valid_serial(s: &str) -> bool {
    s.strip_prefix("emulator-").is_some_and(|p| (1..=5).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))
}

/// `emulator.exe -avd <nome>` (a janela do emulador aparece; o console não).
pub fn emulator_start(sdk: &Path, name: &str) {
    if valid_avd(name) {
        run_hidden(Some(sdk.join(r"emulator\emulator.exe")), vec!["-avd".into(), name.into()], "emulator");
    }
}

/// `adb -s <serial> emu kill`.
pub fn emulator_kill(sdk: &Path, serial: &str) {
    if valid_serial(serial) {
        run_hidden(Some(sdk.join(r"platform-tools\adb.exe")), ["-s", serial, "emu", "kill"].map(str::to_owned).to_vec(), "adb emu kill");
    }
}

/// Abre um `.exe` com argumentos (Android Studio, editor), sem esperar o resultado.
pub fn exe(path: PathBuf, args: Vec<String>, what: &'static str) {
    open(Target::Exe(path, args), what);
}

/// Pasta no Explorer (verbo "explore": arquivo no lugar da pasta falha em vez de abrir).
pub fn folder(dir: PathBuf) {
    open(Target::Folder(dir), "Explorer");
}

/// Encerra o processo `pid` (dono de uma porta) se ainda for `name`, numa thread curta.
pub fn kill(pid: u32, name: String) {
    spawn(move || {
        if let Err(e) = frog_devland_win::tools::kill(pid, &name) {
            eprintln!("[frog-devland] encerrar {pid}: {e}");
        }
    });
}

/// Encerra os `pids` (todos de `name`, conferido um a um), numa thread curta: quantos foram negados
/// (acesso: processo de administrador). Os que já saíram não contam.
pub fn kill_all(pids: Vec<u32>, name: String) -> Task<usize> {
    bg(move || {
        pids
            .iter()
            .filter(|&&pid| match frog_devland_win::tools::kill(pid, &name) {
                Ok(()) => false,
                Err(e) => {
                    eprintln!("[frog-devland] encerrar {pid}: {e}");
                    frog_devland_win::tools::is_access_denied(&e)
                }
            })
            .count()
    })
}

/// Inicia/para o serviço `name` fora da UI: com o usuário atual; negado, pelo `sc.exe` elevado (o
/// Windows pede o UAC). `None` = ok; `Some(texto)` = erro para mostrar.
pub fn service(name: String, start: bool) -> Task<Option<String>> {
    use frog_devland_win::services;
    bg(move || match services::control(&name, start) {
        Ok(()) => None,
        Err(e) if frog_devland_win::tools::is_access_denied(&e) => {
            let _com = launch::com_sta();
            let Some(sc) = services::sc_exe() else { return Some(t!("sc.exe não encontrado", "sc.exe not found").to_owned()) };
            match frog_devland_win::tools::run_elevated_wait(&sc, &[if start { "start" } else { "stop" }, &name]) {
                Ok(0) => None,
                // 1223 = o usuário recusou o UAC.
                Err(e) if e.code().0 as u32 == 0x8007_04C7 => Some(t!("Cancelado no pedido de administrador", "Canceled at the administrator prompt").to_owned()),
                Ok(code) => Some(fmt(t!("O serviço não aceitou (código {})", "The service refused (code {})"), &[&code])),
                Err(e) => Some(fmt(t!("Falhou: {}", "Failed: {}"), &[&e.message()])),
            }
        }
        Err(e) => Some(fmt(t!("Falhou: {}", "Failed: {}"), &[&e.message()])),
    })
}

/// Ação de janela (frente, minimizar…), numa thread curta (o Win32 revalida a janela).
pub fn window(h: frog_devland_win::RawHwnd, wpid: u32, op: frog_devland_win::apps::WindowOp) {
    spawn(move || {
        frog_devland_win::apps::apply(h, wpid, op);
    });
}

/// Menu nativo: `f` monta, mostra (bloqueia até escolher) e devolve a mensagem, numa thread
/// `devland-menu` (laço modal do menu fora da UI).
pub fn menu<T: Send + 'static>(fallback: T, f: impl FnOnce() -> T + Send + 'static) -> Task<T> {
    Task::future(async move {
        let (tx, rx) = iced::futures::channel::oneshot::channel();
        let ok = std::thread::Builder::new().name("devland-menu".into()).stack_size(256 * 1024).spawn(move || {
            let _ = tx.send(f());
        });
        // Sem thread (ou ela caiu): devolve `fallback` (quem chama não fica esperando um menu que não veio).
        if ok.is_err() {
            return fallback;
        }
        rx.await.unwrap_or(fallback)
    })
}

/// "Abrir local do arquivo": a pasta do `.exe` com ele selecionado.
pub fn select(exe: PathBuf) {
    spawn(move || {
        let _com = launch::com_sta();
        if let Err(e) = launch::select_in_explorer(&exe) {
            eprintln!("[frog-devland] abrir local: {e}");
        }
    });
}

/// Notificação do Windows (toast), numa thread curta.
pub fn toast(title: String, body: String) {
    spawn(move || {
        let _com = frog_devland_win::launch::com_sta();
        if let Err(e) = frog_devland_win::notify::show(&title, &body) {
            eprintln!("[frog-devland] notificação: {e}");
        }
    });
}

/// `http://localhost:<porta>/` no navegador.
pub fn localhost(port: u16) {
    open(Target::Localhost(port), "navegador");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn running_list() {
        assert!(running_in("\u{feff}Ubuntu\r\ndocker-desktop\r\n", "ubuntu"));
        assert!(!running_in("docker-desktop\r\n", "Ubuntu"));
    }

    #[test]
    fn wt_argv() {
        let wsl = Path::new(r"C:\Windows\System32\wsl.exe");
        let r = wsl_run(wsl, "Ubuntu", Some("/home/eu/a b"), "Ubuntu").unwrap();
        assert_eq!(wt_args(&r).unwrap(), ["new-tab", "-p", "Ubuntu", r"C:\Windows\System32\wsl.exe", "-d", "Ubuntu", "--cd", "/home/eu/a b"]);
        let r = wsl_run(wsl, "Ubuntu", None, "").unwrap();
        assert_eq!(wt_args(&r).unwrap()[1..], [r"C:\Windows\System32\wsl.exe", "-d", "Ubuntu", "--cd", "~"], "sem perfil: sem -p");
        assert!(wsl_run(wsl, "Ubuntu", Some("/a;b"), "").is_none());
        assert!(wsl_run(wsl, "Ubuntu", Some("/a\" ls \"b"), "").is_none());
        assert!(wsl_run(wsl, "-x", Some("/a"), "").is_none());
        assert!(wsl_run(wsl, "Ubuntu", Some("rel"), "").is_none());
        // Título com `-` no início e `;`: limpo; pasta com `;`: recusada.
        let r = Run { exe: Some(PathBuf::from(r"C:\x\claude.exe")), title: Some("--x;y".into()), dir: Some(PathBuf::from(r"C:\p")), ..Run::default() };
        assert_eq!(wt_args(&r).unwrap(), ["new-tab", "--title", "xy", "-d", r"C:\p", r"C:\x\claude.exe"]);
        assert!(wt_args(&Run { dir: Some(PathBuf::from(r"C:\a;b")), ..Run::default() }).is_none());
        // Só o perfil (o perfil roda o próprio comando).
        assert_eq!(wt_args(&Run { profile: "MSYS2 UCRT64".into(), dir: Some(PathBuf::from(r"C:\p")), ..Run::default() }).unwrap(), ["new-tab", "-p", "MSYS2 UCRT64", "-d", r"C:\p"]);
    }

    #[test]
    fn console_argv() {
        let args = vec!["-d".to_owned(), "Ubuntu".to_owned(), "a \"b\"".to_owned()];
        let c = console_command(Path::new(r"C:\Windows\System32\wsl.exe"), &args, Some(Path::new(r"C:\p")));
        assert_eq!(c.get_program(), r"C:\Windows\System32\wsl.exe");
        assert_eq!(c.get_args().collect::<Vec<_>>(), ["-d", "Ubuntu", "a \"b\""], "argv como veio (sem shell)");
        assert_eq!(c.get_current_dir(), Some(Path::new(r"C:\p")));
        assert_eq!(console_command(Path::new(r"C:\x.exe"), &[], None).get_current_dir(), frog_devland_win::system::user_profile(), "nunca a pasta do app");
    }

    #[test]
    fn open_refuses_bad_exe() {
        let r = Run { exe: Some(PathBuf::from(r"C:\nao\existe.exe")), ..Run::default() };
        assert!(open_terminal(&Terminal::Console, &r).is_err());
        assert!(open_terminal(&Terminal::Console, &Run { exe: Some(PathBuf::from(r"C:\x\a.bat")), ..Run::default() }).is_err(), "só .exe");
        assert!(open_terminal(&Terminal::Console, &Run::default()).is_err(), "console sem programa: precisa do WT");
        assert!(!exe_ok(Path::new(r"\\srv\x.exe")) && exe_ok(Path::new(r"C:\x.exe")));
    }

    #[test]
    fn validators() {
        assert!(valid_container_id("a1b2c3d4e5f6"));
        assert!(!valid_container_id("a1b2c3"));
        assert!(!valid_container_id("--help-xxxxx"));
        assert!(valid_avd("Pixel_10"));
        assert!(valid_avd("flutter_emulator"));
        assert!(!valid_avd("-x"));
        assert!(!valid_avd("a b"));
        assert!(valid_serial("emulator-5554"));
        assert!(!valid_serial("emulator-"));
        assert!(!valid_serial("192.168.0.2:5555"));
    }
}
