//! Abrir/rodar programas: ShellExecute (`Exe`, `localhost`), `CreateProcessW` oculto, `output`/`spawn_piped`.
//! Só `.exe` absoluto e local, argv citado, nunca shell. Bloqueia: chamar fora da UI (ShellExecute com [`com_sta`]).
use std::path::{Path, PathBuf};

use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

use windows::Win32::UI::Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

/// COM STA inicializado nesta thread enquanto vivo (o `ShellExecuteExW` pode usar COM).
pub struct Com(std::marker::PhantomData<*const ()>);

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: par do `CoInitializeEx` bem-sucedido desta mesma thread (o tipo não é `Send`).
        unsafe { CoUninitialize() };
    }
}

/// Inicializa COM STA na thread atual; `None` se falhar (ex.: já está em MTA).
pub fn com_sta() -> Option<Com> {
    // SAFETY: inicialização por thread; o guard desfaz no Drop.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok().then_some(Com(std::marker::PhantomData))
}

/// O que abrir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Executável local (caminho absoluto) + argv.
    Exe(PathBuf, Vec<String>),
    /// `http://localhost:<porta>/` no navegador padrão (só localhost: nada vindo de fora vira URL).
    Localhost(u16),
    /// Pasta (absoluta; pode ser `\\wsl.localhost\…`) no Explorer, pelo verbo "explore".
    Folder(PathBuf),
    /// Link `http(s)://` clicado pelo usuário (descrição de tarefa) no navegador padrão; ver [`web_url_ok`].
    Web(String),
}

/// URL aceita para [`Target::Web`]: `http://` ou `https://`, até 2048 caracteres, sem espaço nem controle
/// (nada de `file:`, `javascript:` ou protocolos de apps).
pub fn web_url_ok(u: &str) -> bool {
    let lower = u.get(..8).unwrap_or(u).to_ascii_lowercase();
    // `https://site-conhecido@outro.dev`: o que vem antes do `@` não é o site.
    let host = u.split_once("://").map_or("", |(_, r)| r.split(['/', '?', '#', '\\']).next().unwrap_or(r));
    if host.contains('@') {
        return false;
    }
    (lower.starts_with("https://") || lower.starts_with("http://")) && u.len() <= 2048 && !u.chars().any(|c| c.is_control() || c.is_whitespace() || c == '"')
}

/// `C:\x\y.exe` → `/mnt/c/x/y.exe` (montagem padrão do WSL). `None` fora de uma unidade local. Puro.
pub fn mnt_path(p: &Path) -> Option<String> {
    let s = p.to_string_lossy();
    let b = s.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')).then(|| format!("/mnt/{}{}", (b[0] as char).to_ascii_lowercase(), s[2..].replace('\\', "/")))
}

/// Cita um argumento para que `CommandLineToArgvW` devolva exatamente `a`.
pub fn quote_arg(a: &str) -> String {
    if !a.is_empty() && !a.contains([' ', '\t', '\n', '\x0B', '"']) {
        return a.to_owned();
    }
    let mut out = String::with_capacity(a.len() + 2);
    out.push('"');
    let mut slashes = 0;
    for c in a.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                // Barras antes de aspas dobram, e a aspa é escapada.
                out.extend(std::iter::repeat_n('\\', slashes * 2 + 1));
                out.push('"');
                slashes = 0;
            }
            _ => {
                out.extend(std::iter::repeat_n('\\', slashes));
                out.push(c);
                slashes = 0;
            }
        }
    }
    // Barras finais dobram (antes da aspa de fechamento).
    out.extend(std::iter::repeat_n('\\', slashes * 2));
    out.push('"');
    out
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Só `.exe` absoluto e local: `.bat/.cmd` passariam por `cmd.exe` (args viram comando) e
/// `.lnk/.vbs/.ps1…` por outros handlers.
pub(crate) fn path_ok(p: &Path) -> bool {
    let s = p.as_os_str().to_string_lossy();
    p.is_absolute()
        && !(s.starts_with("\\\\") || s.starts_with("//")) // caminho de rede
        && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"))
}

/// "Abrir local do arquivo": a pasta no Explorer com o `.exe` selecionado (`SHOpenFolderAndSelectItems`).
/// Só `.exe` absoluto e local. Chamar com [`com_sta`].
pub fn select_in_explorer(p: &Path) -> windows::core::Result<()> {
    use windows::Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems};
    let invalid = || windows::core::Error::from_hresult(windows::Win32::Foundation::E_INVALIDARG);
    let s = p.as_os_str().to_string_lossy();
    if !path_ok(p) || s.contains('\0') {
        return Err(invalid());
    }
    let wpath = wide(&s);
    // SAFETY: string UTF-16 terminada em 0 viva durante a chamada; o PIDL criado é liberado com `ILFree`
    // em todos os caminhos.
    unsafe {
        let pidl = ILCreateFromPathW(PCWSTR(wpath.as_ptr()));
        if pidl.is_null() {
            return Err(invalid());
        }
        let r = SHOpenFolderAndSelectItems(pidl, None, 0);
        ILFree(Some(pidl));
        r
    }
}

/// Abre o alvo. Erro = não abriu (caminho inválido, app ausente).
pub fn launch(t: &Target) -> windows::core::Result<()> {
    let invalid = || windows::core::Error::from_hresult(windows::Win32::Foundation::E_INVALIDARG);
    let mut verb = w!("open");
    let (file, params, dir) = match t {
        Target::Exe(p, args) if path_ok(p) => {
            let params = args.iter().map(|a| quote_arg(a)).collect::<Vec<_>>().join(" ");
            let dir = p.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
            (p.to_string_lossy().into_owned(), params, dir)
        }
        Target::Localhost(port) if *port > 0 => (format!("http://localhost:{port}/"), String::new(), String::new()),
        Target::Web(u) if web_url_ok(u) => (u.clone(), String::new(), String::new()),
        // "explore" só existe para pastas: um arquivo no lugar da pasta falha em vez de ser aberto/executado.
        Target::Folder(p) if p.is_absolute() => {
            verb = w!("explore");
            (p.to_string_lossy().into_owned(), String::new(), String::new())
        }
        _ => return Err(invalid()),
    };
    // Navegador e Explorer também não herdam a pasta do app.
    let dir = if dir.is_empty() { neutral_dir().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default() } else { dir };
    // NUL interno cortaria a string no Win32 (ex.: "x.bat\0.exe" passaria pelo filtro).
    if [&file, &params, &dir].iter().any(|s| s.contains('\0')) {
        return Err(invalid());
    }
    let (file, params, dir) = (wide(&file), wide(&params), wide(&dir));
    let opt = |v: &Vec<u16>| if v.len() > 1 { PCWSTR(v.as_ptr()) } else { PCWSTR::null() };
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: verb,
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: opt(&params),
        // Diretório de trabalho = pasta do exe (como o Explorer) ou a neutra, nunca o do Frog Devland.
        lpDirectory: opt(&dir),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: `info` local com cbSize correto; as strings UTF-16 terminadas em 0 vivem até o fim
    // da chamada (síncrona: SEE_MASK_NOASYNC); sem hProcess pedido, nada a fechar.
    unsafe { ShellExecuteExW(&mut info) }
}

/// Pasta de trabalho dos filhos (`%LOCALAPPDATA%\<app>\run`, criada vazia): a do app ficaria presa enquanto
/// eles vivem, e no `%TEMP%` um `compose.yaml` ou `.mcp.json` perdido seria lido. Sem ela, a do usuário.
fn neutral_dir() -> Option<PathBuf> {
    let run = crate::app::local_dir().map(|d| d.join("run")).filter(|d| std::fs::create_dir_all(d).is_ok());
    run.or_else(|| crate::system::user_profile().map(Path::to_path_buf))
}

/// Roda `exe args…` sem janela (console oculto, `CREATE_NO_WINDOW`) e não espera. Só `.exe` absoluto
/// e local; argv citado por [`quote_arg`] (sem shell). Fora de job, em [`neutral_dir`]: pode viver mais que o app.
pub fn run_hidden(exe: &Path, args: &[&str]) -> windows::core::Result<()> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{CREATE_NO_WINDOW, CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW};
    if !path_ok(exe) {
        return Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_INVALIDARG));
    }
    let exe_s = exe.to_string_lossy();
    let cmd: String = std::iter::once(quote_arg(&exe_s)).chain(args.iter().map(|a| quote_arg(a))).collect::<Vec<_>>().join(" ");
    if cmd.contains('\0') {
        return Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_INVALIDARG));
    }
    let app = wide(&exe_s);
    let mut line = wide(&cmd);
    let dir = neutral_dir().map(|d| wide(&d.to_string_lossy()));
    let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut pi = PROCESS_INFORMATION::default();
    // SAFETY: strings UTF-16 terminadas em 0 vivas durante a chamada (a linha é mutável, como a API
    // exige); sem herança de handles; os dois handles devolvidos são fechados logo.
    unsafe {
        CreateProcessW(
            windows::core::PCWSTR(app.as_ptr()),
            Some(windows::core::PWSTR(line.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_NO_WINDOW,
            None,
            dir.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
            &si,
            &mut pi,
        )?;
        let _ = CloseHandle(pi.hThread);
        let _ = CloseHandle(pi.hProcess);
    }
    Ok(())
}

/// `Command` sem janela de console, stdin nulo, em [`neutral_dir`]; só `.exe` absoluto e local (argv sem shell).
fn hidden_command(exe: &Path, args: &[&str]) -> std::io::Result<std::process::Command> {
    use std::os::windows::process::CommandExt;
    if !path_ok(exe) || args.iter().any(|a| a.contains('\0')) {
        return Err(std::io::Error::from(std::io::ErrorKind::InvalidInput));
    }
    let mut c = std::process::Command::new(exe);
    c.args(args).stdin(std::process::Stdio::null()).creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0);
    if let Some(d) = neutral_dir() {
        c.current_dir(d);
    }
    Ok(c)
}

/// Roda `exe args…` sem janela e espera: (sucesso, stdout até `max` bytes, stderr até 64 KiB). O excesso
/// é descartado (o processo não trava no pipe). Bloqueia: fora da UI.
pub fn output(exe: &Path, args: &[&str], max: usize) -> std::io::Result<(bool, Vec<u8>, Vec<u8>)> {
    output_timeout(exe, args, max, None)
}

/// Como [`output`], mas encerra o processo e os filhos dele se passar de `limit` (erro `TimedOut`) ou se o
/// app cair antes. Vigia numa thread que dorme até o prazo ou o fim (sem laço de espera).
pub fn output_timeout(exe: &Path, args: &[&str], max: usize, limit: Option<std::time::Duration>) -> std::io::Result<(bool, Vec<u8>, Vec<u8>)> {
    output_in(exe, args, None, max, limit)
}

/// Como [`output_timeout`], rodando em `cwd` (`None` = a pasta neutra do app).
pub fn output_in(exe: &Path, args: &[&str], cwd: Option<&Path>, max: usize, limit: Option<std::time::Duration>) -> std::io::Result<(bool, Vec<u8>, Vec<u8>)> {
    use std::io::Read;
    use std::process::Stdio;
    use std::sync::{Arc, Mutex, atomic::AtomicBool, atomic::Ordering};
    let mut cmd = hidden_command(exe, args)?;
    if let Some(d) = cwd {
        cmd.current_dir(d);
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    // Com prazo, num job: o `wsl.exe` abre outro `wsl.exe`, que seguraria o pipe se só o primeiro morresse.
    let (mut child, job) = if limit.is_some() { spawn_contained(cmd)? } else { (cmd.spawn()?, None) };
    let job = Arc::new(job);
    let err = child.stderr.take();
    let stdout = child.stdout.take();
    let child = Arc::new(Mutex::new(child));
    let expired = Arc::new(AtomicBool::new(false));
    let (done, wait) = std::sync::mpsc::channel::<()>();
    if let Some(limit) = limit {
        let (c, x, j) = (Arc::clone(&child), Arc::clone(&expired), Arc::clone(&job));
        let _ = std::thread::Builder::new().name("devland-deadline".into()).stack_size(64 * 1024).spawn(move || {
            if wait.recv_timeout(limit) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
                x.store(true, Ordering::SeqCst);
                if let Some(j) = j.as_ref() {
                    j.terminate();
                }
                if let Ok(mut c) = c.lock() {
                    let _ = c.kill();
                }
            }
        });
    }
    // stderr em paralelo (senão um pipe cheio trava o outro). Sem thread: o pipe fecha e o filho recebe EPIPE.
    let errt = std::thread::Builder::new().name("devland-stderr".into()).stack_size(64 * 1024).spawn(move || {
        let mut v = Vec::new();
        if let Some(mut e) = err {
            let _ = (&mut e).take(64 * 1024).read_to_end(&mut v);
            let _ = std::io::copy(&mut e, &mut std::io::sink());
        }
        v
    });
    let mut out = Vec::new();
    if let Some(mut o) = stdout {
        let _ = (&mut o).take(max as u64).read_to_end(&mut out);
        let _ = std::io::copy(&mut o, &mut std::io::sink());
    }
    // stdout fechou: o processo está saindo; o vigia só mata se o prazo vencer antes disto.
    let status = child.lock().map_err(|_| std::io::Error::other("lock"))?.wait();
    let err = errt.ok().and_then(|t| t.join().ok()).unwrap_or_default();
    let _ = done.send(());
    if expired.load(Ordering::SeqCst) {
        return Err(std::io::ErrorKind::TimedOut.into());
    }
    // Terminou no prazo: o que ele deixou rodando de propósito segue vivo.
    if let Some(j) = job.as_ref() {
        j.release();
    }
    Ok((status?.success(), out, err))
}

/// Inicia `exe args…` sem janela com stdout em pipe (stderr nulo), para fluxos longos (ex.:
/// `docker events`), dentro de um [`Job`] próprio: soltar o `Job` (ou o app cair) encerra a árvore inteira.
/// `None` = sem job: quem chama mata o filho.
pub fn spawn_piped(exe: &Path, args: &[&str]) -> std::io::Result<(std::process::Child, Option<Job>)> {
    let mut c = hidden_command(exe, args)?;
    c.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    spawn_contained(c)
}

/// Inicia `c` (sem janela) já dentro de um [`Job`]: nasce suspenso, entra no job e só então roda, para nenhum
/// neto escapar. `None` = sem job (o Windows recusou): roda assim mesmo.
fn spawn_contained(mut c: std::process::Command) -> std::io::Result<(std::process::Child, Option<Job>)> {
    use std::os::windows::process::CommandExt;
    use windows::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};
    let mut child = c.creation_flags(CREATE_NO_WINDOW.0 | CREATE_SUSPENDED.0).spawn()?;
    let job = Job::new().and_then(|j| j.assign(&child).map(|()| j)).inspect_err(|e| eprintln!("[frog-devland] job do filho: {e}")).ok();
    if let Err(e) = resume(child.id()) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(e.into());
    }
    Ok((child, job))
}

/// Solta a thread de um processo recém-criado suspenso (o `std` não expõe o handle dela; só existe uma).
fn resume(pid: u32) -> windows::core::Result<()> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next};
    use windows::Win32::System::Threading::{OpenThread, ResumeThread, THREAD_SUSPEND_RESUME};
    let mut e = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..Default::default() };
    // SAFETY: `e` local com `dwSize` correto; o snapshot e a thread são nossos e fechados aqui. O PID não é
    // reciclado: quem chama mantém o `Child` (e o handle do processo) aberto.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0)?;
        let mut more = Thread32First(snap, &mut e);
        while more.is_ok() && e.th32OwnerProcessID != pid {
            more = Thread32Next(snap, &mut e);
        }
        let _ = CloseHandle(snap);
        more?;
        let thread = OpenThread(THREAD_SUSPEND_RESUME, false, e.th32ThreadID)?;
        let r = if ResumeThread(thread) == u32::MAX { Err(windows::core::Error::from_thread()) } else { Ok(()) };
        let _ = CloseHandle(thread);
        r
    }
}

/// Filho sem janela, stdin/stdout em pipe, em `cwd`, sem as variáveis `remove_env` e com as de `env`, dentro de um [`Job`]
/// próprio: soltar o `Job` (ou o app cair) encerra a árvore inteira. Só `.exe` absoluto e local.
pub fn spawn_duplex(exe: &Path, args: &[&str], cwd: &Path, remove_env: &[&str], env: &[(&str, &str)]) -> std::io::Result<(std::process::Child, Option<Job>)> {
    use std::process::Stdio;
    let mut c = hidden_command(exe, args)?;
    c.current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    for k in remove_env {
        c.env_remove(k);
    }
    c.envs(env.iter().copied());
    spawn_contained(c)
}

/// Job do Windows com `KILL_ON_JOB_CLOSE`: fechar o handle (soltar, ou o processo do app terminar, até por
/// crash) encerra todos os processos dele, netos incluídos.
#[derive(Debug)]
pub struct Job(isize);

impl Job {
    fn new() -> windows::core::Result<Job> {
        use windows::Win32::System::JobObjects::{CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE};
        // SAFETY: cria um job sem nome e sem segurança especial; o handle é nosso (fechado no `Drop`).
        let h = unsafe { CreateJobObjectW(None, None) }?;
        // Se falhar, `job` cai no `Drop` e o handle é fechado.
        let job = Job(h.0 as isize);
        job.limit(JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE)?;
        Ok(job)
    }

    fn limit(&self, flags: windows::Win32::System::JobObjects::JOB_OBJECT_LIMIT) -> windows::core::Result<()> {
        use windows::Win32::System::JobObjects::{JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject};
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = flags;
        // SAFETY: `info` é a struct certa para `JobObjectExtendedLimitInformation`, com o tamanho dela; o
        // handle do job é nosso e vivo.
        unsafe { SetInformationJobObject(self.handle(), JobObjectExtendedLimitInformation, (&raw const info).cast(), size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32) }
    }

    /// Soltar o job deixa de encerrar os processos dele.
    fn release(&self) {
        let _ = self.limit(windows::Win32::System::JobObjects::JOB_OBJECT_LIMIT(0));
    }

    fn handle(&self) -> windows::Win32::Foundation::HANDLE {
        windows::Win32::Foundation::HANDLE(self.0 as *mut _)
    }

    fn assign(&self, child: &std::process::Child) -> windows::core::Result<()> {
        use std::os::windows::io::AsRawHandle;
        // SAFETY: o handle do job é nosso e vivo; o do filho o `Child` mantém aberto durante a chamada.
        unsafe { windows::Win32::System::JobObjects::AssignProcessToJobObject(self.handle(), windows::Win32::Foundation::HANDLE(child.as_raw_handle())) }
    }

    /// Encerra agora todos os processos do job.
    pub fn terminate(&self) {
        // SAFETY: handle do job vivo; encerrar um job vazio ou já encerrado é inofensivo.
        let _ = unsafe { windows::Win32::System::JobObjects::TerminateJobObject(self.handle(), 1) };
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: o handle é nosso e fechado uma vez só (aqui).
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(self.handle()) };
    }
}

#[cfg(test)]
mod tests {
    use super::{mnt_path, neutral_dir, output, output_timeout, quote_arg, spawn_piped};
    use std::io::Read;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    /// `cmd.exe` só nos testes: um pai que abre um neto (`ping`) com o mesmo stdout, como o `wsl.exe`.
    fn cmd() -> PathBuf {
        PathBuf::from(std::env::var_os("SystemRoot").expect("SystemRoot")).join(r"System32\cmd.exe")
    }
    const NETO: [&str; 3] = ["/d", "/c", "ping -n 30 127.0.0.1"];

    #[test]
    fn dropping_the_job_kills_the_grandchild() {
        let (mut child, job) = spawn_piped(&cmd(), &NETO).expect("spawn");
        let mut out = child.stdout.take().expect("stdout");
        out.read_exact(&mut [0u8; 8]).expect("o neto escreveu");
        let t = Instant::now();
        drop(job.expect("job"));
        // Fim do pipe = ninguém mais o segura, nem o neto.
        out.read_to_end(&mut Vec::new()).expect("fim");
        assert!(t.elapsed() < Duration::from_secs(10), "{:?}", t.elapsed());
        let _ = child.wait();
    }

    #[test]
    fn deadline_kills_the_grandchild() {
        let t = Instant::now();
        let e = output_timeout(&cmd(), &NETO, 4096, Some(Duration::from_secs(1))).expect_err("prazo");
        assert_eq!(e.kind(), std::io::ErrorKind::TimedOut);
        assert!(t.elapsed() < Duration::from_secs(10), "{:?}", t.elapsed());
    }

    #[test]
    fn children_run_outside_the_app_folder() {
        for limit in [None, Some(Duration::from_secs(20))] {
            // `/u`: UTF-16 no pipe (na página OEM, um usuário com acento sairia errado).
            let args = ["/d", "/u", "/c", "cd"];
            let (ok, out, _) = if limit.is_some() { output_timeout(&cmd(), &args, 4096, limit) } else { output(&cmd(), &args, 4096) }.expect("cd");
            let wide: Vec<u16> = out.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
            let dir = PathBuf::from(String::from_utf16_lossy(&wide).trim());
            assert!(ok);
            assert_eq!(dir.canonicalize().ok(), neutral_dir().and_then(|d| d.canonicalize().ok()));
        }
    }

    #[test]
    fn wsl_mount_path() {
        assert_eq!(mnt_path(Path::new(r"C:\Users\eu\frog-statusline.exe")).as_deref(), Some("/mnt/c/Users/eu/frog-statusline.exe"));
        assert_eq!(mnt_path(Path::new(r"D:/x")).as_deref(), Some("/mnt/d/x"));
        assert!(mnt_path(Path::new(r"\\srv\x.exe")).is_none());
    }

    #[test]
    fn quoting_matches_commandlinetoargvw_rules() {
        assert_eq!(quote_arg("abc"), "abc");
        assert_eq!(quote_arg(""), "\"\"");
        assert_eq!(quote_arg("a b"), "\"a b\"");
        assert_eq!(quote_arg(r#"say "hi""#), r#""say \"hi\"""#);
        assert_eq!(quote_arg(r"C:\dir with space\"), r#""C:\dir with space\\""#);
        assert_eq!(quote_arg(r#"a\"b"#), r#""a\\\"b""#);
        // Metacaracteres de cmd não têm significado aqui (não há shell).
        assert_eq!(quote_arg("&calc"), "&calc");
    }
}
