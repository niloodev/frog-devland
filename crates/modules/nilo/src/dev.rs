//! Aba Desenvolvimento, em duas sub-abas:
//! - **WSL**: distro (estado, memória × limite do `.wslconfig`, versão do WSL/kernel, rede), disco
//!   (ocupado no Windows × usado via `df`; Compactar: esparso = `fstrim` com o WSL ligado,
//!   senão diskpart elevado com ele parado) e versões das ferramentas da distro.
//! - **Windows**: atalhos (shells detectados, Terminal, editor), Android (Studio + emuladores), versões
//!   das ferramentas pelo recurso do `.exe` (sem executar) e variáveis/PATH com copiar.
//!
//! Sem WSL (`[dev] wsl = "off"` ou nenhuma distro), só o lado Windows existe e nada do WSL é lido.
//!
//! Tudo é lido ao abrir a aba ou no ↻, numa thread curta; nada fica rodando.
use crate::actions;
use frog_devland_i18n::{fmt, t};
use iced::Task;
use std::path::PathBuf;
use std::time::Instant;

/// Ferramentas procuradas na distro (`<nome> --version`).
const WSL_TOOLS: [&str; 14] = ["git", "node", "npm", "pnpm", "bun", "deno", "python3", "docker", "go", "rustc", "cargo", "java", "dotnet", "flutter"];
/// Ferramentas procuradas no Windows (PATH via `SearchPathW`; só `.exe`, versão pelo recurso, nada executado).
const WIN_TOOLS: [(&str, &str); 13] = [
    ("git", "git.exe"),
    ("node", "node.exe"),
    ("pnpm", "pnpm.exe"),
    ("bun", "bun.exe"),
    ("deno", "deno.exe"),
    ("python", "python.exe"),
    ("java", "java.exe"),
    ("rustc", "rustc.exe"),
    ("cargo", "cargo.exe"),
    ("go", "go.exe"),
    ("dotnet", "dotnet.exe"),
    ("flutter", "flutter.exe"),
    ("adb", "adb.exe"),
];
/// Variáveis de ambiente mostradas (as que existirem), além do PATH.
const ENV_KEYS: [&str; 8] = ["JAVA_HOME", "ANDROID_HOME", "ANDROID_SDK_ROOT", "GOPATH", "CARGO_HOME", "RUSTUP_HOME", "NVM_HOME", "PYTHONPATH"];
/// "Copiado" some depois disso (o mesmo tempo em todas as ilhas).
pub use frog_devland_ui::COPIED_FOR;

/// Sub-aba.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sub {
    /// WSL / distro.
    #[default]
    Wsl,
    /// Windows / MSYS / Android.
    Windows,
}

/// Uma ferramenta: nome e versão (`None` = não encontrada; `Some("")` = encontrada sem versão).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    /// Nome.
    pub name: &'static str,
    /// Versão.
    pub version: Option<String>,
}

/// Disco virtual da distro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disk {
    /// `ext4.vhdx`.
    pub path: PathBuf,
    /// Tamanho lógico do arquivo (bytes).
    pub bytes: u64,
    /// Bytes realmente ocupados no Windows (menor que `bytes` se esparso).
    pub alloc: u64,
    /// VHDX esparso (`sparseVhd`): o diskpart não compacta; libera-se com `fstrim` dentro da distro.
    pub sparse: bool,
}

/// Informações do WSL lidas sem ligar nada (`wsl --version` e `.wslconfig`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WslInfo {
    /// Versão do WSL.
    pub version: Option<String>,
    /// Versão do kernel.
    pub kernel: Option<String>,
    /// `memory=` do `.wslconfig` (texto como está, ex.: `8GB`).
    pub memory: Option<String>,
    /// `networkingMode=` do `.wslconfig`.
    pub networking: Option<String>,
}

/// Estado do WSL para as ações da aba.
#[derive(Debug, Clone, Copy, Default)]
pub struct WslGate {
    /// Distro pronta (dá para usar `wsl -d`).
    pub ready: bool,
    /// WSL rodando (vmmem).
    pub running: bool,
    /// Nem ligando nem desligando.
    pub idle: bool,
}

/// Mensagens da aba.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Trocar de sub-aba.
    Sub(Sub),
    /// Leitura do Windows: ferramentas, variáveis, disco do WSL e informações do WSL.
    Windows(Vec<Tool>, Vec<(String, String)>, Option<Disk>, WslInfo),
    /// Leitura da distro: versões e espaço usado (`df`).
    Wsl(Vec<Tool>, Option<u64>),
    /// Reler tudo.
    Refresh,
    /// Mostrar/esconder as entradas do PATH.
    TogglePath,
    /// Copiar a variável `i` de `env` (`Some(j)` = só a entrada `j` do PATH): sem clonar o valor no `view`.
    Copy(usize, Option<usize>),
    /// Liberar espaço do disco: `fstrim` (esparso, WSL ligado) ou diskpart elevado (WSL parado).
    Compact,
    /// Compactação/`fstrim` terminou (disco relido).
    Compacted(Result<Option<Disk>, String>),
}

/// Atalho do cartão Windows (a lista sai de `Eff::shortcuts`, conforme o que a máquina tem).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    /// Um shell detectado (PowerShell, Git Bash, MSYS2, Cygwin).
    Shell(frog_devland_env::ShellKind),
    /// Windows Terminal no perfil padrão.
    Terminal,
    /// O editor padrão (`dev.editor`).
    Editor(frog_devland_env::EditorKind),
}

impl Shortcut {
    /// Rótulo do botão (nomes próprios: iguais em todo idioma).
    pub fn label(self) -> &'static str {
        use frog_devland_env::ShellKind as K;
        match self {
            Self::Shell(K::Pwsh | K::WindowsPowerShell) => "PowerShell",
            Self::Shell(K::GitBash) => "Git Bash",
            // O ambiente MSYS do MSYS2 (o que o atalho abre).
            Self::Shell(K::Msys2) => "MSYS",
            Self::Shell(K::Cygwin) => "Cygwin",
            Self::Terminal => "Terminal",
            Self::Editor(e) => e.name(),
        }
    }
}

/// Estado da aba.
#[derive(Debug, Default)]
pub struct Dev {
    /// Sub-aba atual.
    pub sub: Sub,
    /// Ferramentas do Windows (`None` = lendo).
    pub win_tools: Option<Vec<Tool>>,
    /// Variáveis (`None` = lendo).
    pub env: Option<Vec<(String, String)>>,
    /// Ferramentas da distro (`None` = não lido / lendo).
    pub wsl_tools: Option<Vec<Tool>>,
    /// Espaço usado dentro da distro (`df`), bytes.
    pub used: Option<u64>,
    /// Versão do WSL, kernel, `.wslconfig`.
    pub info: WslInfo,
    wsl_loading: bool,
    win_loading: bool,
    /// Disco do WSL.
    pub disk: Option<Disk>,
    /// Compactando desde.
    pub compacting: Option<Instant>,
    /// Erro da última compactação (o sucesso aparece na barra do disco).
    pub compact_error: Option<String>,
    /// PATH aberto.
    pub path_open: bool,
    /// Último valor copiado e quando.
    pub copied: Option<(String, Instant)>,
}

/// Primeira "palavra de versão" de uma linha (`v20.11.0`, `Python 3.12.1`, `go version go1.22.0 …`). Puro.
pub fn version_of(out: &str) -> Option<String> {
    let line = out.lines().map(str::trim).find(|l| !l.is_empty())?;
    line.split(|c: char| c.is_whitespace() || c == ',')
        .map(|w| w.trim_start_matches("go").trim_start_matches('v'))
        .find(|w| w.chars().next().is_some_and(|c| c.is_ascii_digit()) && w.contains('.'))
        .map(|w| w.trim_matches('"').chars().take(24).collect())
}

/// `wsl --version` (em qualquer idioma): 1ª linha com versão = WSL, 2ª = kernel. Puro.
pub fn parse_wsl_version(out: &str) -> (Option<String>, Option<String>) {
    let mut v = out.lines().filter_map(version_of);
    (v.next(), v.next())
}

/// `memory=` e `networkingMode=` da seção `[wsl2]` do `.wslconfig`. Puro.
pub fn parse_wslconfig(s: &str) -> (Option<String>, Option<String>) {
    let (mut section, mut mem, mut net) = (String::new(), None, None);
    for l in s.lines().map(|l| l.trim_start_matches('\u{feff}').split('#').next().unwrap_or("").trim()) {
        if l.starts_with('[') {
            section = l.trim_matches(['[', ']']).trim().to_ascii_lowercase();
        } else if section == "wsl2"
            && let Some((k, v)) = l.split_once('=')
        {
            let v = v.split('#').next().unwrap_or("").trim().chars().take(24).collect::<String>();
            match k.trim().to_ascii_lowercase().as_str() {
                "memory" => mem = Some(v),
                "networkingmode" => net = Some(v),
                _ => {}
            }
        }
    }
    (mem, net)
}

/// Bytes de um tamanho do `.wslconfig` ("8GB", "8192MB" ou só o número em bytes; base 1024). Puro.
pub fn size_bytes(s: &str) -> Option<u64> {
    let s = s.trim();
    let (n, unit) = s.split_at(s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len()));
    let shift = match unit.trim().to_ascii_uppercase().as_str() {
        "" | "B" => 0,
        "K" | "KB" => 10,
        "M" | "MB" => 20,
        "G" | "GB" => 30,
        "T" | "TB" => 40,
        _ => return None,
    };
    n.parse::<u64>().ok()?.checked_mul(1 << shift).filter(|b| *b > 0)
}

/// Bytes usados na saída de `df -B1 --output=used /` (2ª linha). Puro.
pub fn parse_df(out: &str) -> Option<u64> {
    out.lines().nth(1)?.trim().parse().ok()
}

/// Ferramentas e variáveis do Windows; com `wsl`, também o disco da distro e `wsl --version`/`.wslconfig`.
fn read_windows(distro: String, wsl: bool) -> Msg {
    let tools = WIN_TOOLS
        .iter()
        .map(|(name, exe)| {
            let path = frog_devland_win::tools::search_path(exe);
            Tool { name, version: path.map(|p| frog_devland_win::tools::file_version(&p).unwrap_or_default()) }
        })
        .collect();
    let all = frog_devland_win::registry::environment();
    let mut env: Vec<(String, String)> = ENV_KEYS.iter().filter_map(|k| all.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).cloned()).collect();
    if let Some(p) = all.iter().find(|(n, _)| n.eq_ignore_ascii_case("PATH")) {
        env.push(p.clone());
    }
    // Sem WSL (ou `wsl = "off"`): nada do WSL é lido.
    let mut info = WslInfo::default();
    if !wsl {
        return Msg::Windows(tools, env, None, info);
    }
    // `wsl --version` só consulta o serviço (não liga a distro); `.wslconfig` é um arquivo do usuário.
    if let Some(wsl) = actions::wsl_exe()
        && let Ok((true, out, _)) = frog_devland_win::launch::output(&wsl, &["--version"], 8192)
    {
        (info.version, info.kernel) = parse_wsl_version(&crate::docker::decode(&out));
    }
    if let Some(cfg) = frog_devland_win::system::user_profile().and_then(|p| small_text(&p.join(".wslconfig"))) {
        (info.memory, info.networking) = parse_wslconfig(&cfg);
    }
    Msg::Windows(tools, env, disk_of(&distro), info)
}

/// Lê um arquivo de texto pequeno (≤ 64 KiB).
fn small_text(p: &std::path::Path) -> Option<String> {
    use std::io::Read;
    let mut s = String::new();
    std::fs::File::open(p).ok()?.take(64 * 1024).read_to_string(&mut s).ok()?;
    Some(s)
}

/// Disco (`ext4.vhdx`) da distro e o tamanho atual.
fn disk_of(distro: &str) -> Option<Disk> {
    let d = frog_devland_win::registry::wsl_distros().into_iter().find(|d| d.name.eq_ignore_ascii_case(distro))?;
    let path = d.base.join("ext4.vhdx");
    use std::os::windows::fs::MetadataExt;
    let meta = std::fs::metadata(&path).ok()?;
    let bytes = meta.len();
    let sparse = meta.file_attributes() & FILE_ATTRIBUTE_SPARSE_FILE != 0;
    let alloc = frog_devland_win::tools::allocated_size(&path).unwrap_or(bytes);
    Some(Disk { path, bytes, alloc, sparse })
}

/// `FILE_ATTRIBUTE_SPARSE_FILE`.
const FILE_ATTRIBUTE_SPARSE_FILE: u32 = 0x200;
/// Prazo do `fstrim` (disco grande demora; travado, é encerrado).
const TRIM_LIMIT: std::time::Duration = std::time::Duration::from_secs(600);
/// Caminho absoluto: o `--exec` como root não acha `fstrim` pelo PATH (fica em `/usr/sbin`).
const FSTRIM: &str = "/usr/sbin/fstrim";

/// Disco esparso: `fstrim /` como root na distro (WSL ligado; sem admin). O Windows devolve os blocos
/// livres ao disco na hora.
fn trim(distro: String) -> Msg {
    let fail = |e: String| {
        eprintln!("[frog-devland] liberar espaço: {e}");
        Msg::Compacted(Err(e))
    };
    // Nunca liga a distro por conta própria.
    if !crate::WSL_READY.load(std::sync::atomic::Ordering::SeqCst) {
        return fail(t!("ligue o WSL para liberar o espaço", "turn on WSL to release the space").into());
    }
    let Some(wsl) = actions::wsl_exe() else { return fail(t!("wsl.exe não encontrado", "wsl.exe not found").into()) };
    // A distro pode ter parado sozinha (ociosidade) com a VM no ar: `wsl -d` a religaria.
    if actions::distro_running_checked(&distro) != Some(true) {
        return fail(t!("ligue o WSL para liberar o espaço", "turn on WSL to release the space").into());
    }
    match frog_devland_win::launch::output_timeout(&wsl, &["-d", &distro, "-u", "root", "--exec", FSTRIM, "/"], 4096, Some(TRIM_LIMIT)) {
        Ok((true, ..)) => Msg::Compacted(Ok(disk_of(&distro))),
        Ok((false, o, e)) => {
            let msg = crate::docker::decode(if e.is_empty() { &o } else { &e });
            if !crate::WSL_READY.load(std::sync::atomic::Ordering::SeqCst) {
                return fail(t!("o WSL foi desligado durante a liberação", "WSL was turned off during the release").into());
            }
            let line = msg.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or(t!("falhou", "failed")).chars().filter(|c| !c.is_control()).take(80).collect::<String>();
            fail(format!("fstrim: {line}"))
        }
        Err(e) if e.kind() == std::io::ErrorKind::TimedOut => fail(t!("o fstrim passou de 10 min e foi encerrado", "fstrim took over 10 min and was stopped").into()),
        Err(e) => fail(e.to_string()),
    }
}

/// Versões das ferramentas e espaço usado (`df`) na distro. Para no meio se o WSL cair.
fn read_wsl(distro: String) -> Msg {
    let Some(wsl) = actions::wsl_exe() else { return Msg::Wsl(Vec::new(), None) };
    // WSL caiu no meio (⏻, ociosidade): não chama mais `wsl -d` (religaria a distro).
    let ready = || crate::WSL_READY.load(std::sync::atomic::Ordering::SeqCst);
    let run = |args: &[&str]| -> Option<String> {
        if !ready() {
            return None;
        }
        let mut a = vec!["-d", distro.as_str(), "--exec"];
        a.extend_from_slice(args);
        let (ok, o, e) = frog_devland_win::launch::output(&wsl, &a, 4096).ok()?;
        ok.then(|| crate::docker::decode(if o.is_empty() { &e } else { &o }))
    };
    let used = run(&["df", "-B1", "--output=used", "/"]).as_deref().and_then(parse_df);
    let tools = WSL_TOOLS.iter().map(|name| Tool { name, version: run(&[name, "--version"]).map(|t| version_of(&t).unwrap_or_default()) }).collect();
    Msg::Wsl(tools, used)
}

/// `X:\…\ext4.vhdx` local: sem UNC (`\\`), `..`, aspas ou quebras de linha (vai para o diskpart elevado). Puro.
fn local_vhdx(p: &str) -> bool {
    let b = p.as_bytes();
    b.len() > 3
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && b[2] == b'\\'
        && !p.contains(['"', '/'])
        // ASCII sem controle: o diskpart lê o script na página de código do console (acento chegaria trocado).
        && p.bytes().all(|b| (0x20..0x7f).contains(&b))
        && !p.split('\\').any(|s| s == "..")
        && p.to_ascii_lowercase().ends_with("\\ext4.vhdx")
}

/// Script do diskpart para compactar `vhdx` (já validado). Puro.
fn diskpart_script(vhdx: &str) -> String {
    format!("select vdisk file=\"{vhdx}\"\r\nattach vdisk readonly\r\ncompact vdisk\r\ndetach vdisk\r\nexit\r\n")
}

/// Compacta o `ext4.vhdx` com o `diskpart` elevado. Só com a distro parada (confirmado aqui).
fn compact(disk: PathBuf, distro: String) -> Msg {
    let fail = |e: String| {
        eprintln!("[frog-devland] compactar: {e}");
        Msg::Compacted(Err(e))
    };
    let (Some(windows), Some(local)) = (frog_devland_win::system::windows_dir(), frog_devland_win::system::local_app_data()) else { return fail(t!("pastas do sistema", "system folders").into()) };
    let path = disk.to_string_lossy().into_owned();
    if !local_vhdx(&path) {
        return fail(t!("caminho do disco inválido", "invalid disk path").into());
    }
    // Sem resposta do `wsl` conta como "rodando" (não arrisca anexar o disco em uso).
    if actions::distro_running_checked(&distro) != Some(false) {
        return fail(t!("desligue o WSL antes de compactar", "turn off WSL before compacting").into());
    }
    // Virou esparso depois da última leitura: o diskpart falharia; não pede o UAC à toa.
    if disk_of(&distro).is_some_and(|d| d.sparse) {
        return fail(t!("disco esparso: use com o WSL ligado", "sparse disk: use it with WSL on").into());
    }
    if !path.is_ascii() {
        return fail(t!("caminho do disco com acentos não é suportado pelo diskpart", "diskpart doesn't support accents in the disk path").into());
    }
    // Script na pasta do app (do usuário, pela API), recriado e FECHADO antes do UAC: o diskpart precisa
    // abri-lo sem conflito de compartilhamento. Conferido logo antes de elevar.
    let dir = local.join(frog_devland_win::app::app_name());
    let script = dir.join("compact.txt");
    let body = diskpart_script(&path);
    let written = std::fs::create_dir_all(&dir).and_then(|()| {
        let _ = std::fs::remove_file(&script);
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&script)?;
        f.write_all(body.as_bytes())?;
        f.sync_all()
    });
    if let Err(e) = written {
        return fail(format!("script: {e}"));
    }
    if small_text(&script).as_deref() != Some(body.as_str()) {
        let _ = std::fs::remove_file(&script);
        return fail(t!("script do diskpart alterado", "diskpart script was changed").into());
    }
    let _com = frog_devland_win::launch::com_sta();
    let r = frog_devland_win::tools::run_elevated_wait(&windows.join(r"System32\diskpart.exe"), &["/s", &script.to_string_lossy()]);
    let _ = std::fs::remove_file(&script);
    match r {
        Ok(0) => Msg::Compacted(Ok(disk_of(&distro))),
        Ok(code) => fail(fmt(t!("o diskpart terminou com código {}", "diskpart ended with code {}"), &[&code])),
        Err(e) if e.code().0 as u32 == 0x8007_04C7 => fail(t!("cancelado no aviso do Windows", "canceled at the Windows prompt").into()),
        Err(e) => fail(e.message()),
    }
}

impl Dev {
    /// Lendo algo (esqueleto/barra animam).
    pub fn busy(&self) -> bool {
        self.win_loading || self.wsl_loading || self.compacting.is_some()
    }

    /// Lê o que falta (ao abrir a aba). `wsl` = o WSL está em uso (senão nada dele é lido); a distro só é
    /// consultada com o WSL pronto.
    pub fn ensure(&mut self, distro: &str, wsl: bool, wsl_ready: bool) -> Task<Msg> {
        let mut tasks = Vec::new();
        if self.win_tools.is_none() && !self.win_loading {
            self.win_loading = true;
            let d = distro.to_owned();
            tasks.push(actions::bg(move || read_windows(d, wsl)));
        }
        if wsl_ready && self.wsl_tools.is_none() && !self.wsl_loading {
            self.wsl_loading = true;
            let d = distro.to_owned();
            tasks.push(actions::bg(move || read_wsl(d)));
        }
        Task::batch(tasks)
    }

    /// Dá para compactar agora: esparso pede o WSL pronto (fstrim); o diskpart, o WSL parado. Nunca no
    /// meio de ligar/desligar nem com outra compactação.
    pub fn can_compact(&self, g: WslGate) -> bool {
        self.compacting.is_none() && g.idle && self.disk.as_ref().is_some_and(|d| if d.sparse { g.ready } else { !g.running })
    }

    /// Aplica uma mensagem (`distro` = a efetiva; `wsl` = o WSL está em uso).
    pub fn update(&mut self, m: Msg, distro: &str, wsl: bool, g: WslGate) -> Task<Msg> {
        let wsl_ready = g.ready;
        match m {
            Msg::Sub(s) => self.sub = s,
            Msg::Windows(t, e, d, info) => {
                self.win_loading = false;
                self.win_tools = Some(t);
                self.env = Some(e);
                self.disk = d;
                self.info = info;
            }
            Msg::Wsl(t, used) => {
                self.wsl_loading = false;
                self.wsl_tools = Some(t);
                self.used = used.or(self.used);
            }
            Msg::Refresh => {
                self.win_tools = None;
                self.wsl_tools = None;
                return self.ensure(distro, wsl, wsl_ready);
            }
            Msg::TogglePath => self.path_open = !self.path_open,
            Msg::Copy(i, part) => {
                let Some((_, v)) = self.env.as_ref().and_then(|e| e.get(i)) else { return Task::none() };
                let v = match part {
                    Some(j) => match v.split(';').filter(|p| !p.is_empty()).nth(j) {
                        Some(p) => p.to_owned(),
                        None => return Task::none(),
                    },
                    None => v.clone(),
                };
                self.copied = Some((v.clone(), Instant::now()));
                return iced::clipboard::write(v);
            }
            Msg::Compact => {
                if self.can_compact(g)
                    && let Some(d) = self.disk.clone()
                {
                    self.compacting = Some(Instant::now());
                    self.compact_error = None;
                    let distro = distro.to_owned();
                    return actions::bg(move || if d.sparse { trim(distro) } else { compact(d.path, distro) });
                }
            }
            Msg::Compacted(r) => {
                self.compacting = None;
                match r {
                    Ok(d) => {
                        self.compact_error = None;
                        if d.is_some() {
                            self.disk = d;
                        }
                    }
                    // Uma linha só (mensagens do Windows trazem `\r\n`), curta.
                    Err(e) => self.compact_error = Some(e.chars().filter(|c| !c.is_control()).take(120).collect()),
                }
            }
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(version_of("v20.11.0\n").as_deref(), Some("20.11.0"));
        assert_eq!(version_of("Python 3.12.1").as_deref(), Some("3.12.1"));
        assert_eq!(version_of("go version go1.22.0 linux/amd64").as_deref(), Some("1.22.0"));
        assert_eq!(version_of("git version 2.43.0").as_deref(), Some("2.43.0"));
        assert_eq!(version_of("Docker version 27.1.1, build 6312585").as_deref(), Some("27.1.1"));
        assert_eq!(version_of("openjdk 21.0.2 2024-01-16").as_deref(), Some("21.0.2"));
        assert_eq!(version_of("sem versão"), None);
    }

    #[test]
    fn compact_gate() {
        let disk = |sparse| Some(Disk { path: PathBuf::from(r"C:\a\ext4.vhdx"), bytes: 10, alloc: 8, sparse });
        let g = |ready, running, idle| WslGate { ready, running, idle };
        let mut d = Dev { disk: disk(true), ..Dev::default() };
        assert!(d.can_compact(g(true, true, true)));
        assert!(!d.can_compact(g(false, false, true)), "esparso pede o WSL ligado");
        assert!(!d.can_compact(g(true, true, false)), "nunca ligando/desligando");
        d.disk = disk(false);
        assert!(d.can_compact(g(false, false, true)));
        assert!(!d.can_compact(g(true, true, true)), "diskpart pede o WSL parado");
    }

    #[test]
    fn wsl_reads() {
        let (v, k) = parse_wsl_version("Versão do WSL: 2.4.11.0\n\nVersão do kernel: 5.15.167.4-1\nVersão do WSLg: 1.0.65\n");
        assert_eq!((v.as_deref(), k.as_deref()), (Some("2.4.11.0"), Some("5.15.167.4-1")));
        let (m, n) = parse_wslconfig("[wsl2]\nnetworkingMode=mirrored\nmemory=8GB # limite\n[experimental]\nmemory=1GB\n");
        assert_eq!((m.as_deref(), n.as_deref()), (Some("8GB"), Some("mirrored")));
        assert_eq!(parse_df("    Used\n41012345600\n"), Some(41_012_345_600));
        assert_eq!(parse_df("lixo"), None);
        assert_eq!((size_bytes("8GB"), size_bytes("8192 MB"), size_bytes("1024")), (Some(8 << 30), Some(8 << 30), Some(1024)));
        for s in ["", "GB", "0GB", "8 gatos", "-1GB", "99999999999999999TB"] {
            assert_eq!(size_bytes(s), None, "{s}");
        }
        assert!(local_vhdx(r"C:\Users\eu\AppData\Local\Packages\X\LocalState\ext4.vhdx"));
        assert!(!local_vhdx(r"\\srv\x\ext4.vhdx"));
        assert!(diskpart_script(r"C:\a\ext4.vhdx").starts_with("select vdisk file=\"C:\\a\\ext4.vhdx\""));
    }
}
