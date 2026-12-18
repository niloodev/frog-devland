//! Ações e leituras fora da UI: threads curtas, sempre argv com `.exe` absoluto (nunca shell).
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

/// A distro está rodando (`wsl --list --running --quiet`, que não liga nada). Bloqueia: fora da UI.
pub fn distro_running(distro: &str) -> bool {
    let Some(wsl) = wsl_exe() else { return false };
    let Ok((_, out, _)) = launch::output(&wsl, &["--list", "--running", "--quiet"], 64 * 1024) else { return false };
    running_in(&crate::docker::decode(&out), distro)
}

/// Como [`distro_running`], mas `None` quando o `wsl` não respondeu (quem precisa de certeza trata como rodando).
pub fn distro_running_checked(distro: &str) -> Option<bool> {
    let wsl = wsl_exe()?;
    let (_, out, _) = launch::output(&wsl, &["--list", "--running", "--quiet"], 64 * 1024).ok()?;
    Some(running_in(&crate::docker::decode(&out), distro))
}

/// `$HOME` do usuário padrão da distro (`wsl -d <distro> --exec printenv HOME`). Só chamar com a distro
/// rodando (o comando a ligaria). Bloqueia: fora da UI.
pub fn wsl_home(distro: &str) -> Option<String> {
    let wsl = wsl_exe()?;
    let (ok, out, _) = launch::output(&wsl, &["-d", distro, "--exec", "printenv", "HOME"], 4096).ok()?;
    let h = String::from_utf8(out).ok()?.trim().to_owned();
    let safe = h.starts_with('/') && h.len() <= 256 && !h.split('/').any(|p| p == "..") && h.bytes().all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b));
    (ok && safe).then_some(h)
}

/// `distro` aparece na saída do `wsl --list --quiet`. Puro.
fn running_in(list: &str, distro: &str) -> bool {
    list.lines().any(|l| l.trim().trim_matches('\u{feff}').eq_ignore_ascii_case(distro))
}

/// `wt.exe`: alias oficial em `%LOCALAPPDATA%\Microsoft\WindowsApps` (pasta pela API).
fn wt_exe() -> Option<PathBuf> {
    frog_devland_win::system::local_app_data().map(|d| d.join("Microsoft").join("WindowsApps").join("wt.exe"))
}

/// Windows Terminal (`wt.exe`, alias oficial em `%LOCALAPPDATA%\Microsoft\WindowsApps`) no `profile`
/// (vazio = padrão do WT), opcionalmente na pasta `dir`.
pub fn terminal(profile: &str, dir: Option<PathBuf>) {
    let Some(wt) = wt_exe() else { return };
    let mut args = Vec::new();
    if !profile.is_empty() {
        args.extend(["-p".to_owned(), profile.to_owned()]);
    }
    if let Some(d) = dir {
        // `;` separa subcomandos no `wt`: pasta com `;` não é aceita.
        let d = d.to_string_lossy().into_owned();
        if d.contains(';') {
            return;
        }
        args.extend(["-d".to_owned(), d]);
    }
    open(Target::Exe(wt, args), "terminal");
}

/// Argumentos do `wt` para uma aba nova no `profile` rodando `wsl -d <distro> --cd <dir>`. `None` se algo
/// tiver `;` (separa subcomandos no `wt`), distro inválida ou pasta não absoluta. Puro.
fn wsl_terminal_args(wsl: &Path, profile: &str, distro: &str, dir: &str) -> Option<Vec<String>> {
    let distro_ok = !distro.is_empty() && !distro.starts_with('-') && distro.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    let wsl = wsl.to_string_lossy().into_owned();
    // `"` também: o `wt` remonta a linha de comando do filho e um nome de pasta com aspas viraria argumento.
    let bad = |s: &&str| s.contains([';', '"']) || s.chars().any(char::is_control);
    if !distro_ok || !dir.starts_with('/') || [profile, dir, wsl.as_str()].iter().any(bad) {
        return None;
    }
    let mut args = vec!["new-tab".to_owned()];
    if !profile.is_empty() {
        args.extend(["-p".to_owned(), profile.to_owned()]);
    }
    args.extend([wsl, "-d".into(), distro.into(), "--cd".into(), dir.into()]);
    Some(args)
}

/// Windows Terminal no `profile` (aparência) com o shell do WSL já na pasta Linux `dir`. O `-d` com
/// `\\wsl.localhost` não vale: o perfil do WSL ignora a pasta inicial.
pub fn wsl_terminal(profile: &str, distro: &str, dir: &str) {
    let (Some(wt), Some(wsl)) = (wt_exe(), wsl_exe()) else { return };
    match wsl_terminal_args(&wsl, profile, distro, dir) {
        Some(args) => open(Target::Exe(wt, args), "terminal WSL"),
        None => eprintln!("[frog-devland] terminal WSL: distro, perfil ou pasta inválidos"),
    }
}

/// `claude.exe`: `nilo.claude` (se preenchido), PATH, `~\.local\bin` ou o `~/.local/bin` do MSYS
/// (`C:\msys64\home\<usuário>`). Bloqueia (disco): fora da UI.
pub fn claude_exe(cfg: &str) -> Option<PathBuf> {
    if !cfg.is_empty() {
        let is_exe = |p: &PathBuf| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"));
        return Some(PathBuf::from(cfg)).filter(|p| crate::android::local_path(p) && is_exe(p) && p.is_file());
    }
    // PATH à mão (o `SearchPathW` olharia antes a pasta atual do processo): só entradas locais absolutas.
    let path = std::env::var_os("PATH").unwrap_or_default();
    if let Some(p) = std::env::split_paths(&path).filter(|d| crate::android::local_path(d)).map(|d| d.join("claude.exe")).find(|p| p.is_file()) {
        return Some(p);
    }
    let home = frog_devland_win::system::user_profile()?;
    let user = home.file_name()?;
    let drive = home.components().next()?;
    // `C:` + `\` + `msys64\home\<usuário>` (raiz da unidade do perfil).
    let mut msys = PathBuf::from(drive.as_os_str());
    msys.push(std::path::Component::RootDir);
    msys.push(r"msys64\home");
    msys.push(user);
    [home.join(r".local\bin\claude.exe"), msys.join(r".local\bin\claude.exe")].into_iter().find(|p| p.is_file())
}

/// Claude Code numa aba nova do Windows Terminal na pasta `dir`, já rodando a skill `/limpeza-pc`.
pub fn claude_cleanup(claude: PathBuf, dir: PathBuf) -> Result<(), String> {
    let wt = wt_exe().ok_or(t!("Windows Terminal não encontrado", "Windows Terminal not found"))?;
    let d = dir.to_string_lossy().into_owned();
    // Sem `;` (separa subcomandos no `wt`) e sem UNC (o Claude leria `.claude/` remoto); pasta existente.
    let local = crate::android::local_path;
    if d.contains(';') || claude.to_string_lossy().contains(';') || !local(&dir) || !local(&claude) || !dir.is_dir() {
        return Err(t!("caminho inválido", "invalid path").into());
    }
    let args = ["new-tab", "--title", t!("Limpeza", "Cleanup"), "-d", &d, &claude.to_string_lossy(), "/limpeza-pc"].map(|s| s.to_string()).to_vec();
    open(Target::Exe(wt, args), "claude");
    Ok(())
}

/// Retoma a sessão `id` do Claude Code numa aba nova do Windows Terminal na pasta `dir` (`--resume`).
/// `id` = UUID da sessão (hex e `-`); título só exibição (sem `;`, até 60 caracteres).
pub fn claude_resume(claude: PathBuf, dir: PathBuf, id: &str, title: &str) -> Result<(), String> {
    let wt = wt_exe().ok_or(t!("Windows Terminal não encontrado", "Windows Terminal not found"))?;
    let d = dir.to_string_lossy().into_owned();
    let local = crate::android::local_path;
    if !session_id_ok(id) || d.contains(';') || claude.to_string_lossy().contains(';') || !local(&dir) || !local(&claude) || !dir.is_dir() {
        return Err(t!("sessão ou pasta inválida", "invalid session or folder").into());
    }
    // Sem `;` (separa subcomandos no `wt`) e sem `-` no início (o `wt` leria como opção).
    let title: String = title.chars().filter(|c| *c != ';' && !c.is_control()).take(60).collect::<String>().trim_start_matches(['-', ' ']).to_owned();
    let title = if title.trim().is_empty() { "Claude".to_owned() } else { title };
    let args = ["new-tab", "--title", &title, "-d", &d, &claude.to_string_lossy(), "--resume", id].map(|s| s.to_string()).to_vec();
    open(Target::Exe(wt, args), "claude --resume");
    Ok(())
}

/// Retoma a sessão `id` do Claude Code do WSL: aba nova do WT no `profile`, `wsl -d <distro> --cd <dir>`
/// rodando `claude --resume <id>` num shell de login (o PATH do usuário acha o `claude`).
pub fn claude_resume_wsl(profile: &str, distro: &str, dir: &str, id: &str) -> Result<(), String> {
    let (wt, wsl) = (wt_exe().ok_or(t!("Windows Terminal não encontrado", "Windows Terminal not found"))?, wsl_exe().ok_or(t!("wsl.exe não encontrado", "wsl.exe not found"))?);
    let mut args = wsl_terminal_args(&wsl, profile, distro, dir).filter(|_| session_id_ok(id)).ok_or(t!("sessão, distro ou pasta inválida", "invalid session, distro or folder"))?;
    // O id já foi validado (só hex e `-`): não há como virar outro comando no shell.
    args.extend(["--".into(), "bash".into(), "-lc".into(), format!("exec claude --resume {id}")]);
    open(Target::Exe(wt, args), "claude --resume (WSL)");
    Ok(())
}

/// Id de sessão do Claude Code: 8–64 de hex e `-`, sem começar com `-` (não vira opção).
pub fn session_id_ok(id: &str) -> bool {
    (8..=64).contains(&id.len()) && !id.starts_with('-') && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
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

/// `docker start|restart <id>` na distro (sem janela).
pub fn docker_container(distro: &str, verb: &'static str, id: &str) {
    if valid_container_id(id) && matches!(verb, "start" | "restart") {
        run_hidden(wsl_exe(), ["-d", distro, "--exec", "docker", verb, id].map(str::to_owned).to_vec(), "docker");
    }
}

/// `docker compose -p <projeto> start|stop` na distro (não precisa do arquivo do compose).
pub fn compose(distro: &str, project: &str, verb: &'static str) {
    if valid_project(project) && matches!(verb, "start" | "stop") {
        run_hidden(wsl_exe(), ["-d", distro, "--exec", "docker", "compose", "-p", project, verb].map(str::to_owned).to_vec(), "docker compose");
    }
}

/// `docker logs -f` do container numa aba nova do Windows Terminal (título = nome).
pub fn docker_logs(distro: &str, id: &str, name: &str) {
    let (Some(wsl), Some(wt)) = (wsl_exe(), wt_exe()) else { return };
    if !valid_container_id(id) {
        return;
    }
    // Título só com nome no padrão do Docker; senão o ID curto.
    let ok = !name.is_empty() && name.len() <= 128 && name.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b));
    let name = if ok { name } else { &id[..12] };
    let args = ["new-tab", "--title", &format!("logs: {name}"), &wsl.to_string_lossy(), "-d", distro, "--exec", "docker", "logs", "-f", "--tail", "200", id]
        .map(|s| s.to_string())
        .to_vec();
    open(Target::Exe(wt, args), "docker logs");
}

/// `docker stop <id>` na distro (sem janela).
pub fn docker_stop(distro: &str, id: &str) {
    if !valid_container_id(id) {
        return;
    }
    run_hidden(wsl_exe(), ["-d", distro, "--exec", "docker", "stop", id].map(str::to_owned).to_vec(), "docker stop");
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

/// Abre um `.exe` com argumentos (Android Studio, VS Code).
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
    fn resume_ids() {
        assert!(session_id_ok("c00ea624-a8e4-4eb5-afe4-772481c7b033"));
        assert!(!session_id_ok("--dangerously-skip-permissions"), "não vira opção");
        assert!(!session_id_ok("abc"), "curto");
        assert!(!session_id_ok("c00ea624 & calc"), "só hex e -");
    }

    #[test]
    fn running_list() {
        assert!(running_in("\u{feff}Ubuntu\r\ndocker-desktop\r\n", "ubuntu"));
        assert!(!running_in("docker-desktop\r\n", "Ubuntu"));
    }

    #[test]
    fn wsl_terminal_argv() {
        let wsl = Path::new(r"C:\Windows\System32\wsl.exe");
        let a = wsl_terminal_args(wsl, "Ubuntu", "Ubuntu", "/home/eu/a b").unwrap();
        assert_eq!(a, ["new-tab", "-p", "Ubuntu", r"C:\Windows\System32\wsl.exe", "-d", "Ubuntu", "--cd", "/home/eu/a b"]);
        assert_eq!(wsl_terminal_args(wsl, "", "Ubuntu", "/x").unwrap()[1], r"C:\Windows\System32\wsl.exe");
        assert!(wsl_terminal_args(wsl, "", "Ubuntu", "/a;b").is_none());
        assert!(wsl_terminal_args(wsl, "", "Ubuntu", "/a\" ls \"b").is_none());
        assert!(wsl_terminal_args(wsl, "", "-x", "/a").is_none());
        assert!(wsl_terminal_args(wsl, "", "Ubuntu", "rel").is_none());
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
