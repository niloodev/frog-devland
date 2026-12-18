//! Aba Android: AVDs (lidos do disco ao abrir a aba), emuladores rodando (processos do snapshot de 2 s
//! e `%TEMP%\avd\running\pid_*.ini`), boot pelo servidor adb (TCP `127.0.0.1:5037`, sem spawnar adb)
//! e Android Studio. Nada roda sem emulador aberto.
use crate::actions;
use frog_devland_env::local_path;
use frog_devland_i18n::t;
use frog_devland_win::sysinfo::Apps;
use iced::Task;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Reconsulta o boot enquanto algum emulador está iniciando.
const BOOT_EVERY: Duration = Duration::from_secs(2);
/// "Iniciando…" sem o emulador aparecer/terminar o boot: desiste.
pub const START_TIMEOUT: Duration = Duration::from_secs(180);
/// "Desligando…" sem o emulador sumir: desiste.
pub const STOP_TIMEOUT: Duration = Duration::from_secs(30);
/// Servidor adb local.
const ADB: &str = "127.0.0.1:5037";
/// Resposta de um `getprop`.
const PROP_MAX: u64 = 256;
/// Prazo total de uma varredura pelo adb.
const SCAN_BUDGET: Duration = Duration::from_secs(5);
/// Limite de leitura: respostas do adb e arquivos `.ini`.
const ADB_MAX: usize = 64 * 1024;

/// AVD criado no Device Manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Avd {
    /// Nome (`-avd <nome>`).
    pub name: String,
    /// Nome amigável ("Pixel 10").
    pub display: String,
    /// Nível de API.
    pub api: Option<u32>,
    /// Pasta `<nome>.avd` (caminho local).
    pub dir: PathBuf,
}

/// Emulador rodando.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Running {
    /// AVD ("" = desconhecido).
    pub name: String,
    /// `emulator-<porta>`.
    pub serial: Option<String>,
    /// Boot completo (sem adb: considerado completo).
    pub booted: bool,
}

/// O que foi encontrado no disco.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Env {
    /// AVDs (erro = pasta ilegível).
    pub avds: Result<Vec<Avd>, String>,
    /// SDK existe (`emulator.exe`).
    pub sdk: bool,
    /// `studio64.exe`, se existe.
    pub studio_exe: Option<PathBuf>,
}

impl Env {
    /// Nada de Android nesta máquina (sem Studio, sem SDK, sem AVD): os cartões saem em vez de avisar.
    pub fn absent(&self) -> bool {
        !self.sdk && self.studio_exe.is_none() && self.avds.as_ref().is_ok_and(Vec::is_empty)
    }
}

/// Ação em curso num AVD.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// Ligando.
    Starting,
    /// Desligando.
    Stopping,
}

/// Mensagens da aba.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Leitura do disco.
    Env(Env),
    /// Emuladores rodando.
    Scanned(Vec<Running>),
    /// Ligar o AVD.
    Start(String),
    /// Abrir o Android Studio.
    Studio,
    /// Reler tudo.
    Refresh,
}

/// Estado da aba.
#[derive(Debug, Default)]
pub struct Android {
    /// Disco (`None` = ainda não leu).
    pub env: Option<Env>,
    loading: bool,
    /// Emuladores rodando.
    pub running: Vec<Running>,
    /// Ações em curso (AVD, ação, desde).
    pub ops: Vec<(String, Op, Instant)>,
    pids: [u32; 8],
    adb: bool,
    scanning: bool,
    last_scan: Option<Instant>,
    /// Desde quando algum emulador está no boot.
    boot_since: Option<Instant>,
    /// Android Studio aberto.
    pub studio: bool,
}

/// Pasta do SDK (config ou `%LOCALAPPDATA%\Android\Sdk`).
pub fn sdk_dir(cfg: &str) -> Option<PathBuf> {
    if cfg.is_empty() { frog_devland_win::system::local_app_data().map(|d| d.join(r"Android\Sdk")) } else { Some(PathBuf::from(cfg)) }
}

fn studio_dir(cfg: &str) -> Option<PathBuf> {
    if cfg.is_empty() { frog_devland_win::system::program_files().map(|d| d.join(r"Android\Android Studio")) } else { Some(PathBuf::from(cfg)) }
}

impl Android {
    /// Carregando o disco ou animando um AVD.
    pub fn busy(&self) -> bool {
        self.loading || !self.ops.is_empty() || self.running.iter().any(|r| !r.booted)
    }

    /// Lendo os AVDs do disco.
    pub fn loading(&self) -> bool {
        self.loading
    }

    /// Emuladores ligados (boot completo).
    pub fn on(&self) -> usize {
        self.running.iter().filter(|r| r.booted).count()
    }

    /// Lê o disco, se ainda não leu (ao abrir a aba).
    pub fn ensure(&mut self, cfg: &frog_devland_config::Nilo) -> Task<Msg> {
        if self.env.is_some() || self.loading { Task::none() } else { self.load(cfg) }
    }

    fn load(&mut self, cfg: &frog_devland_config::Nilo) -> Task<Msg> {
        self.loading = true;
        let (sdk, studio) = (sdk_dir(&cfg.android_sdk), studio_dir(&cfg.android_studio));
        actions::bg(move || Msg::Env(read_env(sdk, studio)))
    }

    fn scan(&mut self, now: Instant) -> Task<Msg> {
        if self.scanning {
            return Task::none();
        }
        self.scanning = true;
        self.last_scan = Some(now);
        let (pids, adb) = (self.pids, self.adb);
        actions::bg(move || Msg::Scanned(scan(pids, adb)))
    }

    /// Nova amostra de processos: relê os emuladores quando mudam e enquanto algum inicia; prazos.
    pub fn on_sample(&mut self, apps: &Apps, now: Instant) -> Task<Msg> {
        self.studio = apps.studio;
        self.adb = apps.adb;
        self.ops.retain(|(_, op, t)| now.saturating_duration_since(*t) < if *op == Op::Starting { START_TIMEOUT } else { STOP_TIMEOUT });
        if apps.emulators != self.pids {
            self.pids = apps.emulators;
            if !apps.any_emulator() {
                self.running.clear();
                self.ops.retain(|(_, op, _)| *op == Op::Starting);
                return Task::none();
            }
            return self.scan(now);
        }
        // Boot que nunca termina (emulador travado/offline): desiste e conta como ligado.
        if self.running.iter().any(|r| !r.booted) {
            if now.saturating_duration_since(*self.boot_since.get_or_insert(now)) > START_TIMEOUT {
                self.running.iter_mut().for_each(|r| r.booted = true);
            }
        } else {
            self.boot_since = None;
        }
        let waiting = self.running.iter().any(|r| !r.booted) || self.ops.iter().any(|(_, op, _)| *op == Op::Starting);
        if apps.any_emulator() && waiting && self.last_scan.is_none_or(|t| now.saturating_duration_since(t) >= BOOT_EVERY) {
            return self.scan(now);
        }
        Task::none()
    }

    /// Começou a desligar o emulador `serial`.
    pub fn stopping(&mut self, serial: &str, now: Instant) {
        if let Some(r) = self.running.iter().find(|r| r.serial.as_deref() == Some(serial)) {
            let key = if r.name.is_empty() { serial.to_owned() } else { r.name.clone() };
            self.ops.retain(|(n, ..)| *n != key);
            self.ops.push((key, Op::Stopping, now));
        }
    }

    /// Ação em curso no AVD `name`.
    pub fn op(&self, name: &str) -> Option<Op> {
        self.ops.iter().find(|(n, ..)| n == name).map(|(_, op, _)| *op)
    }

    /// Aplica uma mensagem.
    pub fn update(&mut self, m: Msg, cfg: &frog_devland_config::Nilo) -> Task<Msg> {
        match m {
            Msg::Env(e) => {
                self.loading = false;
                self.env = Some(e);
            }
            Msg::Scanned(v) => {
                self.scanning = false;
                let up = |n: &str| v.iter().any(|r| r.name == n && r.booted);
                let present = |n: &str| v.iter().any(|r| r.name == n || r.serial.as_deref() == Some(n));
                self.ops.retain(|(n, op, _)| match op {
                    Op::Starting => !up(n),
                    Op::Stopping => present(n),
                });
                self.running = v;
            }
            Msg::Start(name) => {
                if let Some(sdk) = sdk_dir(&cfg.android_sdk)
                    && actions::valid_avd(&name)
                    && self.op(&name).is_none()
                {
                    actions::emulator_start(&sdk, &name);
                    self.ops.push((name, Op::Starting, Instant::now()));
                }
            }
            Msg::Studio => {
                if let Some(exe) = self.env.as_ref().and_then(|e| e.studio_exe.clone()) {
                    actions::exe(exe, Vec::new(), "Android Studio");
                }
            }
            Msg::Refresh => {
                let t = self.load(cfg);
                return if self.pids[0] != 0 { Task::batch([t, self.scan(Instant::now())]) } else { t };
            }
        }
        Task::none()
    }
}

/// `chave=valor` por linha (sem seções). Puro.
fn ini(s: &str) -> impl Iterator<Item = (&str, &str)> {
    s.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim()))
}

fn ini_get<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    ini(s).find(|(k, _)| *k == key).map(|(_, v)| v)
}

/// Nível de API em `android-36` / `system-images\android-36\…`. Puro.
fn api_of(s: &str) -> Option<u32> {
    let i = s.find("android-")? + "android-".len();
    let n: String = s[i..].chars().take_while(char::is_ascii_digit).collect();
    n.parse().ok()
}

/// Pasta dos AVDs: `ANDROID_AVD_HOME`, `ANDROID_USER_HOME\avd` ou `~\.android\avd` (variáveis do SDK,
/// só caminho local).
pub(crate) fn avd_home() -> Option<PathBuf> {
    let env = |k| std::env::var_os(k).map(PathBuf::from).filter(|p: &PathBuf| local_path(p));
    env("ANDROID_AVD_HOME").or_else(|| env("ANDROID_USER_HOME").map(|p| p.join("avd"))).or_else(|| frog_devland_win::system::user_profile().map(|p| p.join(r".android\avd")))
}

/// Lê um arquivo pequeno (≤ 64 KiB) como texto.
fn small(p: &Path) -> Option<String> {
    let f = std::fs::File::open(p).ok()?;
    let mut s = String::new();
    f.take(ADB_MAX as u64).read_to_string(&mut s).ok()?;
    Some(s)
}

/// AVDs de `home` (`<nome>.ini` → `path` → `config.ini`).
fn read_avds(home: &Path) -> Result<Vec<Avd>, String> {
    let rd = std::fs::read_dir(home).map_err(|e| e.to_string())?;
    let mut v = Vec::new();
    for e in rd.flatten().take(256) {
        let p = e.path();
        if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ini")) {
            continue;
        }
        let Some(name) = p.file_stem().and_then(|s| s.to_str()).filter(|n| actions::valid_avd(n)).map(str::to_owned) else { continue };
        let top = small(&p).unwrap_or_default();
        let dir = ini_get(&top, "path").map(PathBuf::from).filter(|p| local_path(p)).unwrap_or_else(|| home.join(format!("{name}.avd")));
        let cfg = small(&dir.join("config.ini")).unwrap_or_default();
        let display = ini_get(&cfg, "avd.ini.displayname").filter(|d| !d.is_empty()).unwrap_or(&name).chars().take(64).collect();
        let api = ini_get(&cfg, "image.sysdir.1").and_then(api_of).or_else(|| ini_get(&top, "target").and_then(api_of));
        v.push(Avd { name, display, api, dir });
    }
    v.sort_by_key(|a| a.display.to_lowercase());
    Ok(v)
}

fn read_env(sdk: Option<PathBuf>, studio: Option<PathBuf>) -> Env {
    let avds = avd_home().ok_or_else(|| t!("pasta dos AVDs desconhecida", "unknown AVD folder").to_owned()).and_then(|h| if h.is_dir() { read_avds(&h) } else { Ok(Vec::new()) });
    let sdk = sdk.is_some_and(|s| s.join(r"emulator\emulator.exe").is_file());
    let studio_exe = studio.map(|s| s.join(r"bin\studio64.exe")).filter(|p| p.is_file());
    Env { avds, sdk, studio_exe }
}

/// Mensagem do protocolo do adb: tamanho em 4 dígitos hex + comando. Puro.
fn frame(cmd: &str) -> String {
    format!("{:04x}{cmd}", cmd.len())
}

fn adb_connect() -> std::io::Result<std::net::TcpStream> {
    let addr: std::net::SocketAddr = ADB.parse().map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
    let s = std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300))?;
    s.set_read_timeout(Some(Duration::from_secs(2)))?;
    s.set_write_timeout(Some(Duration::from_secs(2)))?;
    Ok(s)
}

fn adb_request(s: &mut std::net::TcpStream, cmd: &str) -> std::io::Result<()> {
    s.write_all(frame(cmd).as_bytes())?;
    let mut st = [0u8; 4];
    s.read_exact(&mut st)?;
    if &st == b"OKAY" { Ok(()) } else { Err(std::io::Error::other("adb: FAIL")) }
}

/// Comando `host:` com resposta de tamanho prefixado.
fn adb_host(cmd: &str) -> std::io::Result<String> {
    let mut s = adb_connect()?;
    adb_request(&mut s, cmd)?;
    let mut len = [0u8; 4];
    s.read_exact(&mut len)?;
    let n = usize::from_str_radix(std::str::from_utf8(&len).unwrap_or("x"), 16).map_err(|_| std::io::Error::other("adb: tamanho"))?;
    if n > ADB_MAX {
        return Err(std::io::Error::other("adb: resposta grande"));
    }
    let mut b = vec![0u8; n];
    s.read_exact(&mut b)?;
    Ok(String::from_utf8_lossy(&b).into_owned())
}

/// `getprop <prop>` no dispositivo `serial`.
fn adb_getprop(serial: &str, prop: &str) -> Option<String> {
    let mut s = adb_connect().ok()?;
    adb_request(&mut s, &format!("host:transport:{serial}")).ok()?;
    adb_request(&mut s, &format!("shell:getprop {prop}")).ok()?;
    let mut out = Vec::new();
    s.take(PROP_MAX).read_to_end(&mut out).ok()?;
    Some(String::from_utf8_lossy(&out).trim().to_owned())
}

/// `pid_<n>.ini` → (pid, avd, serial). Puro.
fn parse_pid_ini(file: &str, body: &str) -> Option<(u32, String, Option<String>)> {
    let pid = file.strip_prefix("pid_")?.strip_suffix(".ini")?.parse().ok()?;
    let name = ini_get(body, "avd.name").filter(|n| actions::valid_avd(n))?.to_owned();
    let serial = ini_get(body, "port.serial").and_then(|p| p.parse::<u16>().ok()).map(|p| format!("emulator-{p}"));
    Some((pid, name, serial))
}

/// Emuladores rodando: arquivos do emulador cruzados com os PIDs vivos; boot e nomes que faltam pelo adb.
fn scan(pids: [u32; 8], adb: bool) -> Vec<Running> {
    let mut out: Vec<Running> = Vec::new();
    let dir = std::env::temp_dir().join(r"avd\running");
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten().take(64) {
            let file = e.file_name().to_string_lossy().into_owned();
            let Some((pid, name, serial)) = small(&e.path()).and_then(|b| parse_pid_ini(&file, &b)) else { continue };
            if pid != 0 && pids.contains(&pid) && !out.iter().any(|r| r.name == name) {
                out.push(Running { name, serial, booted: !adb });
            }
        }
    }
    if !adb {
        return out;
    }
    // Prazo total: um servidor lento (ou que não é o adb) não prende a thread.
    let deadline = Instant::now() + SCAN_BUDGET;
    let Ok(devices) = adb_host("host:devices") else {
        // adb não respondeu: estado desconhecido conta como ligado (não fica "Iniciando…" para sempre).
        out.iter_mut().for_each(|r| r.booted = true);
        return out;
    };
    let mut seen: Vec<String> = Vec::new();
    for line in devices.lines() {
        let mut it = line.split_whitespace();
        let (Some(serial), Some(state)) = (it.next(), it.next()) else { continue };
        if !actions::valid_serial(serial) || seen.len() >= 8 || Instant::now() > deadline {
            continue;
        }
        seen.push(serial.to_owned());
        let booted = state == "device" && adb_getprop(serial, "sys.boot_completed").as_deref() == Some("1");
        match out.iter_mut().find(|r| r.serial.as_deref() == Some(serial)) {
            Some(r) => r.booted = booted,
            None => {
                let name = adb_getprop(serial, "ro.boot.qemu.avd_name")
                    .filter(|n| !n.is_empty())
                    .or_else(|| adb_getprop(serial, "ro.kernel.qemu.avd_name"))
                    .filter(|n| actions::valid_avd(n))
                    .unwrap_or_default();
                out.push(Running { name, serial: Some(serial.to_owned()), booted });
            }
        }
    }
    // Rodando mas fora da lista deste adb (outro servidor): desconhecido conta como ligado.
    for r in out.iter_mut().filter(|r| !r.serial.as_ref().is_some_and(|s| seen.contains(s))) {
        r.booted = true;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_android_means_no_cards() {
        let none = Env { avds: Ok(Vec::new()), sdk: false, studio_exe: None };
        assert!(none.absent());
        assert!(!Env { sdk: true, ..none.clone() }.absent(), "SDK sem Studio: mostra os emuladores");
        assert!(!Env { studio_exe: Some("C:\\s.exe".into()), ..none.clone() }.absent());
        assert!(!Env { avds: Err("x".into()), ..none }.absent(), "erro de leitura aparece");
    }

    #[test]
    fn parsing() {
        assert_eq!(frame("host:devices"), "000chost:devices");
        assert_eq!(api_of(r"system-images\android-36\google_apis_playstore\x86_64\"), Some(36));
        assert_eq!(api_of("android-34"), Some(34));
        assert_eq!(api_of("sem"), None);
        let body = "port.serial=5554\nport.adb=5555\navd.name=Pixel_10\navd.dir=C:\\x\n";
        assert_eq!(parse_pid_ini("pid_1234.ini", body), Some((1234, "Pixel_10".into(), Some("emulator-5554".into()))));
        assert_eq!(parse_pid_ini("outro.ini", body), None);
    }

    #[test]
    fn ops_follow_scans() {
        let mut a = Android::default();
        let cfg = frog_devland_config::Nilo::default();
        let now = Instant::now();
        a.ops.push(("Pixel_10".into(), Op::Starting, now));
        let _ = a.update(Msg::Scanned(vec![Running { name: "Pixel_10".into(), serial: Some("emulator-5554".into()), booted: false }]), &cfg);
        assert_eq!(a.op("Pixel_10"), Some(Op::Starting), "ainda no boot");
        let _ = a.update(Msg::Scanned(vec![Running { name: "Pixel_10".into(), serial: Some("emulator-5554".into()), booted: true }]), &cfg);
        assert_eq!(a.op("Pixel_10"), None, "ligou");
        a.stopping("emulator-5554", now);
        assert_eq!(a.op("Pixel_10"), Some(Op::Stopping));
        let _ = a.update(Msg::Scanned(vec![]), &cfg);
        assert_eq!(a.op("Pixel_10"), None, "desligou");
    }
}
