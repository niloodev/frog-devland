//! Dados fixos e fictícios (feature `fixture`) para capturas determinísticas: nada lido do sistema,
//! relógio parado (fases em 0), nada carregando nem "segurando". Por ora só o cenário `base`.
use crate::{HISTORY, Nilo, Port, Ring, WslOp, tab_index};
use crate::{android, cleanup, dev, docker, options, procs, projects};
use frog_devland_i18n::{decimal, t};
use frog_devland_win::procs::Proc;
use frog_devland_win::services::{Service, State as SvcState};
use frog_devland_win::sysinfo::{Apps, Sample, Wsl};
use std::path::PathBuf;

const GB: u64 = 1 << 30;
const MB: u64 = 1 << 20;
/// "Agora" do relógio congelado (segundos Unix): datas relativas saem sempre iguais.
const NOW: u64 = 1_765_000_000;
/// Uma volta de CPU/GPU (0..1), repetida no gráfico.
const CPU_WAVE: [f32; 12] = [0.14, 0.18, 0.25, 0.31, 0.22, 0.17, 0.12, 0.16, 0.28, 0.35, 0.27, 0.19];
const GPU_WAVE: [f32; 12] = [0.06, 0.08, 0.07, 0.12, 0.18, 0.15, 0.09, 0.07, 0.10, 0.14, 0.11, 0.08];

impl Nilo {
    /// Põe dados fixos e fictícios em tudo o que a view lê (sem I/O, relógio parado). Idempotente; mantém
    /// a aba e as sub-abas de `debug_step`. Qualquer cenário cai no `base`.
    pub fn fixture(&mut self, scenario: &str) {
        let _ = scenario;
        self.frozen = true;
        self.cfg = cfg();
        self.title = format!("WSL · {}", self.cfg.distro);
        let s = sample();
        self.last = Some(s);
        self.cpu = ring(&CPU_WAVE, s.cpu);
        self.gpu = ring(&GPU_WAVE, s.gpu.unwrap_or_default());
        // Relógio parado: fases (barras, esqueletos) em 0, sem deslize nem "segurar".
        self.now = self.t0;
        self.tab_from = tab_index(self.tab) as f32;
        self.tab_at = None;
        self.hold = None;
        self.wsl_op = WslOp::Idle;
        self.distro_up = true;
        self.distro_check = None;
        self.checking = false;
        self.ports = Some(vec![port(3000, 4120, "node.exe"), port(5173, 4388, "node.exe"), port(8080, 5012, "java.exe")]);
        self.docker = docker_state();
        self.android = android_state();
        self.dev = dev_state(self.dev.sub);
        self.projects = projects_state(self.projects.side);
        options_state(&mut self.options);
        self.cleanup = cleanup_state();
        self.procs = procs_state(self.procs.sub, self.options.ctx.mode);
    }
}

fn cfg() -> frog_devland_config::Nilo {
    frog_devland_config::Nilo {
        distro: "Ubuntu".into(),
        terminal_profile: "Ubuntu".into(),
        msys_profile: "MSYS2 UCRT64".into(),
        projects: r"C:\Users\dev\projects".into(),
        projects_wsl: "/home/dev/projects".into(),
        notify: true,
        ..Default::default()
    }
}

fn sample() -> Sample {
    Sample {
        cpu: 0.23,
        ram: (14_492_631_040, 34_081_026_048),
        gpu: Some(0.12),
        gpu_temp: Some(48),
        vram: Some((2_684_354_560, Some(8 * GB))),
        wsl: Wsl { running: true, mem: Some(4_509_715_660) },
        apps: Apps { studio: true, adb: true, emulators: [7316, 0, 0, 0, 0, 0, 0, 0] },
    }
}

/// Gráfico cheio: a onda repetida, terminando no valor da amostra.
fn ring(wave: &[f32], last: f32) -> Ring {
    let mut v = [0.0; HISTORY];
    for (i, x) in v.iter_mut().enumerate() {
        *x = wave[i % wave.len()];
    }
    v[HISTORY - 1] = last;
    Ring { v, head: 0, len: HISTORY }
}

fn port(port: u16, pid: u32, name: &str) -> Port {
    Port { port, pid, name: name.into() }
}

fn path(s: &str) -> PathBuf {
    PathBuf::from(s)
}

/// 2 projetos do compose, 5 containers (1 parado); só o banco publica porta (5432). O banco aberto.
fn docker_state() -> docker::Docker {
    let c = |id: &str, name: &str, image: &str, state: &str, status: &str, ports: &str, project: &str| docker::Container {
        id: format!("{id}{}", "0".repeat(52)),
        name: name.into(),
        image: image.into(),
        state: state.into(),
        status: status.into(),
        ports: docker::parse_ports(ports),
        project: project.into(),
    };
    // Já na ordem da listagem: projetos com algo rodando, A–Z; dentro do projeto, A–Z.
    let list = vec![
        c("4be1c0d2a9f3", "api", "api-pagamentos-api:latest", "running", "Up 2 hours (healthy)", "8000/tcp", "api-pagamentos"),
        c("7c2e91a04b58", "worker", "api-pagamentos-worker:latest", "exited", "Exited (0) 3 hours ago", "", "api-pagamentos"),
        c("a3f05d6e1c27", "cache", "redis:7-alpine", "running", "Up 2 hours", "6379/tcp", "loja-web"),
        c("d81b4c39e6a0", "db", "postgres:16-alpine", "running", "Up 2 hours", "0.0.0.0:5432->5432/tcp", "loja-web"),
        c("e5097f2b8c14", "mailpit", "axllent/mailpit:latest", "running", "Up 2 hours", "1025/tcp, 8025/tcp", "loja-web"),
    ];
    let open = list.iter().find(|c| c.name == "db").map(|c| c.id.clone());
    let mut d = docker::Docker::default();
    d.state = docker::State::Ready(list);
    d.open = open;
    d
}

/// SDK com 2 AVDs (1 ligado) e o Android Studio aberto.
fn android_state() -> android::Android {
    let avd = |name: &str, display: &str, api| android::Avd { name: name.into(), display: display.into(), api: Some(api), dir: path(&format!(r"C:\Users\dev\.android\avd\{name}.avd")) };
    let mut a = android::Android::default();
    a.env = Some(android::Env {
        avds: Ok(vec![avd("Medium_Tablet_API_34", "Medium Tablet", 34), avd("Pixel_8_API_35", "Pixel 8", 35)]),
        sdk: true,
        studio_exe: Some(path(r"C:\Program Files\Android\Android Studio\bin\studio64.exe")),
    });
    a.running = vec![android::Running { name: "Pixel_8_API_35".into(), serial: Some("emulator-5554".into()), booted: true }];
    a.studio = true;
    a
}

fn dev_state(sub: dev::Sub) -> dev::Dev {
    let tool = |name, v: Option<&str>| dev::Tool { name, version: v.map(str::to_owned) };
    let mut d = dev::Dev::default();
    d.sub = sub;
    d.win_tools = Some(vec![
        tool("git", Some("2.47.1")),
        tool("node", Some("22.12.0")),
        tool("python", Some("3.13.1")),
        tool("java", Some("21.0.5")),
        tool("rustc", Some("1.83.0")),
        tool("go", None),
        tool("adb", Some("35.0.2")),
    ]);
    d.wsl_tools = Some(vec![
        tool("git", Some("2.43.0")),
        tool("node", Some("20.11.0")),
        tool("npm", Some("10.2.4")),
        tool("python3", Some("3.12.3")),
        tool("docker", Some("27.1.1")),
        tool("go", None),
        tool("rustc", Some("1.83.0")),
        tool("java", None),
    ]);
    let var = |k: &str, v: &str| (k.to_owned(), v.to_owned());
    d.env = Some(vec![
        var("JAVA_HOME", r"C:\Program Files\Eclipse Adoptium\jdk-21.0.5.11-hotspot"),
        var("ANDROID_HOME", r"C:\Users\dev\AppData\Local\Android\Sdk"),
        var("CARGO_HOME", r"C:\Users\dev\.cargo"),
        var("RUSTUP_HOME", r"C:\Users\dev\.rustup"),
        var(
            "PATH",
            r"C:\Windows\system32;C:\Windows;C:\Program Files\Git\cmd;C:\Program Files\nodejs;C:\Users\dev\.cargo\bin;C:\Users\dev\AppData\Local\Android\Sdk\platform-tools",
        ),
    ]);
    d.used = Some(41 * GB);
    d.info = dev::WslInfo { version: Some("2.4.11.0".into()), kernel: Some("5.15.167.4-1".into()), memory: Some("16GB".into()), networking: Some("mirrored".into()) };
    d.disk = Some(dev::Disk { path: path(r"C:\Users\dev\AppData\Local\wsl\ubuntu\ext4.vhdx"), bytes: 128 * GB, alloc: 64 * GB + 300 * MB, sparse: true });
    d
}

/// Pastas na raiz de cada lado (com branch quando é repositório).
fn projects_state(side: projects::Side) -> projects::Projects {
    let e = |name: &str, branch: Option<&str>| projects::Entry { name: name.into(), branch: branch.map(str::to_owned) };
    let list = match side {
        projects::Side::Windows => vec![e("api-pagamentos", Some("main")), e("app-mobile", Some("feat/checkout")), e("loja-web", Some("main")), e("notas", None), e("scripts", None)],
        projects::Side::Wsl => vec![e("api-pagamentos", Some("develop")), e("infra", Some("main")), e("loja-web", Some("fix/carrinho")), e("sandbox", None)],
    };
    let mut p = projects::Projects::default();
    p.side = side;
    p.list = projects::Listing::Ready(list);
    p
}

/// Opções: o que viria do sistema (autostart, distros, perfis, `claude.exe`) e do app (MCP, tema).
fn options_state(o: &mut options::Options) {
    o.ctx.island = Some(("dev".into(), "primary"));
    o.ctx.mcp = Some(Ok(7457));
    o.ctx.mode = "system";
    o.ctx.backdrop = "system";
    // O da execução: sem "Reinicie para aplicar".
    o.ctx.renderer = if frog_devland_ui::cpu_renderer() { "cpu" } else { "gpu" };
    o.autostart = Some(true);
    o.distros = vec!["Ubuntu".into(), "Debian".into()];
    o.profiles = ["Ubuntu", "PowerShell", "Prompt de Comando", "MSYS2 UCRT64"].map(String::from).to_vec();
    o.loading = false;
    o.saving = false;
    o.error = None;
    o.claude = Some(path(r"C:\Users\dev\.local\bin\claude.exe"));
    o.registering = false;
    o.registered = None;
}

/// C: com 60% usado, caches, Docker e emuladores medidos, última limpeza há 3 dias.
fn cleanup_state() -> cleanup::Cleanup {
    let total = 1_000_204_886_016;
    let mut c = cleanup::Cleanup::default();
    c.space = Some((total / 5 * 2, total));
    c.caches = Some(vec![1_288_490_189, 3_650_722_201, 2_254_857_830, 322_122_547]);
    let last = cleanup::Entry { at: NOW - 3 * 86_400, what: "caches".into(), freed: 5_046_586_573 };
    c.last_text = Some(cleanup::last_line(&last, NOW));
    c.claude = Some(path(r"C:\Users\dev\.local\bin\claude.exe"));
    c.avds = Some(vec![("Medium_Tablet_API_34".into(), 6_549_825_126), ("Pixel_8_API_35".into(), 10_522_669_875)]);
    // Rótulos e tamanhos como o `parse_df_line` monta (no idioma da interface).
    let row = |kind, n: f64, unit: &str| cleanup::DfRow { kind, size: format!("{} {unit}", decimal(n, 1)) };
    c.docker = Some(Ok(vec![row(t!("Imagens", "Images"), 12.4, "GB"), row("Containers", 184.2, "MB"), row("Volumes", 3.8, "GB"), row(t!("Cache de build", "Build cache"), 2.6, "GB")]));
    c
}

/// Executáveis fictícios: (nome, caminho, descrição).
const EXES: [(&str, &str, Option<&str>); 13] = [
    ("chrome.exe", r"C:\Program Files\Google\Chrome\Application\chrome.exe", Some("Google Chrome")),
    ("Code.exe", r"C:\Users\dev\AppData\Local\Programs\Microsoft VS Code\Code.exe", Some("Visual Studio Code")),
    ("node.exe", r"C:\Program Files\nodejs\node.exe", Some("Node.js JavaScript Runtime")),
    ("java.exe", r"C:\Program Files\Eclipse Adoptium\jdk-21.0.5.11-hotspot\bin\java.exe", Some("OpenJDK Platform binary")),
    ("WindowsTerminal.exe", r"C:\Program Files\WindowsApps\Microsoft.WindowsTerminal_8wekyb3d8bbwe\WindowsTerminal.exe", Some("Windows Terminal")),
    ("explorer.exe", r"C:\Windows\explorer.exe", Some("Windows Explorer")),
    ("studio64.exe", r"C:\Program Files\Android\Android Studio\bin\studio64.exe", Some("Android Studio")),
    ("qemu-system-x86_64.exe", r"C:\Users\dev\AppData\Local\Android\Sdk\emulator\qemu\windows-x86_64\qemu-system-x86_64.exe", None),
    ("svchost.exe", r"C:\Windows\System32\svchost.exe", Some("Host Process for Windows Services")),
    ("Discord.exe", r"C:\Users\dev\AppData\Local\Discord\app-1.0.9175\Discord.exe", Some("Discord")),
    ("OneDrive.exe", r"C:\Users\dev\AppData\Local\Microsoft\OneDrive\OneDrive.exe", Some("Microsoft OneDrive")),
    ("PowerToys.exe", r"C:\Program Files\PowerToys\PowerToys.exe", Some("PowerToys")),
    ("vmmemWSL", "", None),
];

fn exe(name: &str) -> Option<PathBuf> {
    EXES.iter().find(|(n, ..)| *n == name).map(|(_, p, _)| *p).filter(|p| !p.is_empty()).map(path)
}

/// Processos (13 grupos), janelas da barra (6), bandeja (3) e serviços (8), sem ícones (glifo padrão).
fn procs_state(sub: procs::Sub, mode: &'static str) -> procs::Procs {
    let mut p = procs::Procs::default();
    p.sub = sub;
    let p_ = |pid: u32, name: &str, cpu: f32, mem_mb: u64| Proc { pid, name: name.into(), exe: exe(name), cpu, mem: mem_mb * MB };
    let list = vec![
        p_(6120, "chrome.exe", 0.031, 412),
        p_(6188, "chrome.exe", 0.012, 286),
        p_(6204, "chrome.exe", 0.004, 158),
        p_(6260, "chrome.exe", 0.002, 96),
        p_(5310, "Code.exe", 0.024, 538),
        p_(5344, "Code.exe", 0.008, 214),
        p_(5398, "Code.exe", 0.003, 122),
        p_(4120, "node.exe", 0.018, 186),
        p_(4388, "node.exe", 0.006, 142),
        p_(5012, "java.exe", 0.041, 1_236),
        p_(3870, "WindowsTerminal.exe", 0.005, 118),
        p_(2264, "explorer.exe", 0.003, 164),
        p_(7110, "studio64.exe", 0.022, 2_380),
        p_(7316, "qemu-system-x86_64.exe", 0.064, 3_112),
        p_(1128, "svchost.exe", 0.001, 38),
        p_(1196, "svchost.exe", 0.0, 24),
        p_(1342, "svchost.exe", 0.002, 31),
        p_(8240, "Discord.exe", 0.004, 306),
        p_(8296, "Discord.exe", 0.001, 128),
        p_(8410, "OneDrive.exe", 0.0, 74),
        p_(8522, "PowerToys.exe", 0.001, 58),
        p_(3016, "vmmemWSL", 0.035, 4_300),
    ];
    let win = |hwnd: isize, pid: u32, title: &str, name: &str, minimized: bool| frog_devland_win::apps::AppWindow {
        hwnd,
        wpid: pid,
        pid,
        title: title.into(),
        exe: exe(name),
        minimized,
        maximized: false,
        uwp: false,
    };
    let windows = vec![
        win(0x1_0010, 5310, "loja-web - Visual Studio Code", "Code.exe", false),
        win(0x1_0020, 6120, "localhost:5173 - Google Chrome", "chrome.exe", false),
        win(0x1_0030, 3870, "dev@ubuntu: ~/projects/loja-web", "WindowsTerminal.exe", false),
        win(0x1_0040, 7110, "app-mobile - MainActivity.kt", "studio64.exe", false),
        win(0x1_0050, 7316, "Android Emulator - Pixel_8_API_35:5554", "qemu-system-x86_64.exe", false),
        win(0x1_0060, 2264, "Downloads", "explorer.exe", true),
    ];
    let tray: Vec<frog_devland_win::tray::TrayApp> = [(8240, "Discord.exe"), (8410, "OneDrive.exe"), (8522, "PowerToys.exe")]
        .into_iter()
        .filter_map(|(pid, name)| Some(frog_devland_win::tray::TrayApp { pid, exe: exe(name)?, packaged: false }))
        .collect();
    // Ícones "lidos" sem imagem (glifo padrão) e descrições: nada fica para ler.
    let mut icons: Vec<(procs::IconKey, Option<frog_devland_win::appicon::Rgba>)> = EXES.iter().filter_map(|(n, ..)| exe(n)).map(|e| (procs::IconKey::Exe(e), None)).collect();
    icons.extend(windows.iter().map(|w| (procs::IconKey::Window(w.hwnd, w.wpid, w.exe.clone()), None)));
    let descs = EXES.iter().filter_map(|(n, _, d)| Some((exe(n)?, d.map(str::to_owned)))).collect();
    let _ = p.update(procs::Msg::Loaded(icons, descs), mode);
    let _ = p.update(procs::Msg::Sample(list), mode);
    let _ = p.update(procs::Msg::Listed(windows, tray), mode);
    let svc = |name: &str, display: &str, state, pid, stoppable| Service { name: name.into(), display: display.into(), state, pid, stoppable };
    let services = vec![
        svc("Audiosrv", "Áudio do Windows", SvcState::Running, 3120, true),
        svc("Dnscache", "Cliente DNS", SvcState::Running, 1880, false),
        svc("Spooler", "Spooler de Impressão", SvcState::Running, 2764, true),
        svc("W32Time", "Horário do Windows", SvcState::Running, 1544, true),
        svc("WSLService", "Serviço do WSL", SvcState::Running, 4410, true),
        svc("MongoDB", "MongoDB Server", SvcState::Stopped, 0, false),
        svc("postgresql-x64-16", "postgresql-x64-16", SvcState::Stopped, 0, false),
        svc("wuauserv", "Windows Update", SvcState::Stopped, 0, false),
    ];
    let _ = p.update(procs::Msg::Services(services), mode);
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Msg, Tab};

    fn look() -> frog_devland_ui::Look {
        frog_devland_ui::Look::new(&frog_devland_config::Theme::default(), None)
    }

    #[test]
    fn every_step_renders_settled() {
        let mut n = Nilo::default();
        for i in 0..n.debug_steps() {
            let _ = n.debug_step(i);
            n.fixture("base");
            assert!(!n.animating(), "tela {i}: nada animando");
            assert!(n.wsl_ready(), "tela {i}: WSL pronto");
            let _ = n.view(&look());
        }
        assert_eq!(n.tab, Tab::Options);
    }

    #[test]
    fn steps_keep_subtabs_and_side() {
        let mut n = Nilo::default();
        n.fixture("base");
        let _ = n.debug_step(2);
        n.fixture("x");
        assert_eq!((n.tab, n.dev.sub), (Tab::Dev, dev::Sub::Windows));
        let _ = n.debug_step(3);
        n.fixture("base");
        assert_eq!((n.tab, n.projects.side), (Tab::Projects, projects::Side::Wsl));
        assert!(matches!(&n.projects.list, projects::Listing::Ready(v) if v.iter().any(|e| e.name == "infra")));
        let _ = n.debug_step(8);
        n.fixture("base");
        assert_eq!((n.tab, n.procs.sub), (Tab::Processes, procs::Sub::Services));
        assert_eq!(n.procs.svc_shown.len(), 8);
    }

    #[test]
    fn idempotent_over_live_data() {
        let mut n = Nilo::default();
        n.fixture("base");
        let before = (n.last, n.cpu.ordered(), n.ports.clone(), n.docker.count(), n.procs.count);
        // Dados vivos chegando entre os passos: o fixture seguinte sobrescreve.
        let _ = n.update(Msg::Ports(Vec::new()));
        let _ = n.update(Msg::Procs(procs::Msg::Sample(Vec::new())));
        n.fixture("base");
        assert_eq!(before, (n.last, n.cpu.ordered(), n.ports.clone(), n.docker.count(), n.procs.count));
        assert_eq!(n.phase(1.0), 0.0, "relógio parado");
    }

    #[test]
    fn data_is_fictitious() {
        let mut n = Nilo::default();
        n.fixture("base");
        let s = format!("{n:?}").to_lowercase();
        for real in ["littl", "ezeq"] {
            assert!(!s.contains(real), "dado real no fixture: {real}");
        }
    }
}
