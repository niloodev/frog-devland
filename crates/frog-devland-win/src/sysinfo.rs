//! Amostras do sistema para a ilha Dev: CPU, RAM, GPU (uso, VRAM, temperatura) e WSL. Sem evento no
//! sistema para isso: quem usa chama [`Sampler::sample`] num intervalo (thread própria, fora da UI).
//! GPU: NVML (`nvml.dll` do driver NVIDIA, só de System32) quando existe; senão contadores PDH (qualquer
//! fabricante, sem temperatura).
use windows::Win32::Foundation::{CloseHandle, FILETIME, FreeLibrary, HMODULE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW,
    PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{GetSystemTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::core::{PCSTR, s, w};

/// Estado do WSL 2 (a VM utilitária).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Wsl {
    /// VM do WSL rodando (processo `vmmemWSL`).
    pub running: bool,
    /// Memória da VM (bytes), se o Windows deixar ler.
    pub mem: Option<u64>,
}

/// Uma amostra.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sample {
    /// Uso de CPU (0..1), média desde a amostra anterior.
    pub cpu: f32,
    /// RAM em uso / total (bytes).
    pub ram: (u64, u64),
    /// Uso da GPU (0..1).
    pub gpu: Option<f32>,
    /// Temperatura da GPU (°C).
    pub gpu_temp: Option<u32>,
    /// VRAM em uso e total (bytes; total pode faltar).
    pub vram: Option<Vram>,
    /// WSL.
    pub wsl: Wsl,
    /// Android Studio, adb, emuladores.
    pub apps: Apps,
}

fn ticks(f: FILETIME) -> u64 {
    (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)
}

/// CPU % entre duas leituras `(idle, kernel, user)` (kernel inclui idle). Puro.
pub fn cpu_usage(prev: (u64, u64, u64), now: (u64, u64, u64)) -> f32 {
    let idle = now.0.saturating_sub(prev.0);
    let total = now.1.saturating_sub(prev.1) + now.2.saturating_sub(prev.2);
    if total == 0 { 0.0 } else { (1.0 - idle as f64 / total as f64).clamp(0.0, 1.0) as f32 }
}

fn system_times() -> Option<(u64, u64, u64)> {
    let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: três FILETIME locais válidos.
    unsafe { GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)) }.ok()?;
    Some((ticks(i), ticks(k), ticks(u)))
}

fn ram() -> (u64, u64) {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: struct local com `dwLength` certo.
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_err() {
        return (0, 0);
    }
    (m.ullTotalPhys.saturating_sub(m.ullAvailPhys), m.ullTotalPhys)
}

/// Ferramentas de desenvolvimento vistas no mesmo snapshot de processos do WSL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Apps {
    /// Android Studio aberto (`studio64.exe`).
    pub studio: bool,
    /// Servidor adb rodando (`adb.exe`).
    pub adb: bool,
    /// PIDs de emuladores Android (`emulator.exe`, `qemu-system-*.exe`), até 8; resto = 0.
    pub emulators: [u32; 8],
}

impl Apps {
    /// Algum emulador rodando.
    pub fn any_emulator(&self) -> bool {
        self.emulators[0] != 0
    }
}

/// Classifica um nome de processo. Sem I/O.
/// Só `vmmemWSL` conta como WSL: `vmmem` também é de outras VMs (Sandbox, Hyper-V), e tomá-lo por WSL
/// faria a ilha chamar `wsl.exe` e ligar o WSL sozinha.
fn classify(name: &str, wsl: &mut Option<u32>, apps: &mut Apps, pid: u32) {
    let is = |n: &str| name.eq_ignore_ascii_case(n);
    if is("vmmemWSL") {
        *wsl = Some(pid);
    } else if is("studio64.exe") {
        apps.studio = true;
    } else if is("adb.exe") {
        apps.adb = true;
    } else if (is("emulator.exe") || (name.len() > 12 && name.get(..12).is_some_and(|p| p.eq_ignore_ascii_case("qemu-system-"))))
        && let Some(slot) = apps.emulators.iter_mut().find(|p| **p == 0)
    {
        *slot = pid;
    }
}

/// Nomes (`x.exe`) dos processos `pids` (os que existirem), num snapshot só.
pub fn process_names(pids: &[u32]) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    if pids.is_empty() {
        return out;
    }
    // SAFETY: snapshot nosso, fechado no fim; `e` local com `dwSize` certo.
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            if pids.contains(&e.th32ProcessID) {
                let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                out.push((e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..n])));
            }
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

/// Um snapshot de processos: WSL (`vmmemWSL`, com working set, best effort) e apps.
fn procs() -> (Wsl, Apps) {
    let mut apps = Apps::default();
    let mut found = None;
    // SAFETY: snapshot nosso, fechado no fim; `e` local com `dwSize` certo; handles abertos são fechados.
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return (Wsl::default(), apps) };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            let name = String::from_utf16_lossy(&e.szExeFile[..n]);
            classify(&name, &mut found, &mut apps, e.th32ProcessID);
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
        let Some(pid) = found else { return (Wsl::default(), apps) };
        let mem = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok().and_then(|h| {
            let mut c = PROCESS_MEMORY_COUNTERS { cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
            let r = GetProcessMemoryInfo(h, &mut c, c.cb).is_ok().then_some(c.WorkingSetSize as u64);
            let _ = CloseHandle(h);
            r.filter(|v| *v > 0)
        });
        (Wsl { running: true, mem }, apps)
    }
}

// NVML (API C estável do driver NVIDIA).
type NvmlDevice = *mut core::ffi::c_void;
#[repr(C)]
#[derive(Default)]
struct NvmlUtil {
    gpu: u32,
    memory: u32,
}
#[repr(C)]
#[derive(Default)]
struct NvmlMem {
    total: u64,
    free: u64,
    used: u64,
}

type FnVoid = unsafe extern "C" fn() -> i32;
type FnByIndex = unsafe extern "C" fn(u32, *mut NvmlDevice) -> i32;
type FnTemp = unsafe extern "C" fn(NvmlDevice, u32, *mut u32) -> i32;
type FnUtil = unsafe extern "C" fn(NvmlDevice, *mut NvmlUtil) -> i32;
type FnMem = unsafe extern "C" fn(NvmlDevice, *mut NvmlMem) -> i32;
type RawProc = unsafe extern "system" fn() -> isize;
/// VRAM em uso e total (bytes).
type Vram = (u64, Option<u64>);
/// Leitura da GPU: uso, temperatura, VRAM.
type GpuRead = (Option<f32>, Option<u32>, Option<Vram>);

struct Nvml {
    lib: HMODULE,
    shutdown: FnVoid,
    temp: FnTemp,
    util: FnUtil,
    mem: FnMem,
    dev: NvmlDevice,
}

impl Nvml {
    /// Carrega `nvml.dll` só de System32 e pega a GPU 0. `None` sem driver NVIDIA.
    fn load() -> Option<Self> {
        // SAFETY: carrega só de System32 (sem DLL hijack pela pasta do app); os símbolos são da API
        // pública do NVML com as assinaturas C documentadas; a lib é liberada no Drop (ou aqui na falha).
        unsafe {
            let lib = LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let sym = |n: PCSTR| GetProcAddress(lib, n);
            let (Some(init), Some(shutdown), Some(by_index), Some(temp), Some(util), Some(mem)) = (
                sym(s!("nvmlInit_v2")),
                sym(s!("nvmlShutdown")),
                sym(s!("nvmlDeviceGetHandleByIndex_v2")),
                sym(s!("nvmlDeviceGetTemperature")),
                sym(s!("nvmlDeviceGetUtilizationRates")),
                sym(s!("nvmlDeviceGetMemoryInfo")),
            ) else {
                let _ = FreeLibrary(lib);
                return None;
            };
            let init = std::mem::transmute::<RawProc, FnVoid>(init);
            let by_index = std::mem::transmute::<RawProc, FnByIndex>(by_index);
            let shutdown = std::mem::transmute::<RawProc, FnVoid>(shutdown);
            if init() != 0 {
                let _ = FreeLibrary(lib);
                return None;
            }
            let mut dev: NvmlDevice = core::ptr::null_mut();
            if by_index(0, &mut dev) != 0 {
                shutdown();
                let _ = FreeLibrary(lib);
                return None;
            }
            Some(Self {
                lib,
                shutdown,
                temp: std::mem::transmute::<RawProc, FnTemp>(temp),
                util: std::mem::transmute::<RawProc, FnUtil>(util),
                mem: std::mem::transmute::<RawProc, FnMem>(mem),
                dev,
            })
        }
    }

    fn read(&self) -> GpuRead {
        let (mut t, mut u, mut m) = (0u32, NvmlUtil::default(), NvmlMem::default());
        // SAFETY: device obtido do próprio NVML (vivo até o shutdown no Drop); ponteiros para locais.
        unsafe {
            let temp = ((self.temp)(self.dev, 0, &mut t) == 0).then_some(t); // 0 = NVML_TEMPERATURE_GPU
            let util = ((self.util)(self.dev, &mut u) == 0).then(|| u.gpu as f32 / 100.0);
            let mem = ((self.mem)(self.dev, &mut m) == 0).then_some((m.used, Some(m.total)));
            (util, temp, mem)
        }
    }
}

impl Drop for Nvml {
    fn drop(&mut self) {
        // SAFETY: pares do init/LoadLibrary bem-sucedidos em `load`.
        unsafe {
            (self.shutdown)();
            let _ = FreeLibrary(self.lib);
        }
    }
}

/// Contadores PDH da GPU (uso do motor 3D, memória dedicada), qualquer fabricante.
struct Pdh {
    query: PDH_HQUERY,
    util: PDH_HCOUNTER,
    mem: PDH_HCOUNTER,
}

impl Pdh {
    fn open() -> Option<Self> {
        // SAFETY: query/contadores nossos, fechados no Drop (ou aqui na falha); caminhos são literais.
        unsafe {
            let mut q = PDH_HQUERY::default();
            if PdhOpenQueryW(None, 0, &mut q) != 0 {
                return None;
            }
            let (mut util, mut mem) = (PDH_HCOUNTER::default(), PDH_HCOUNTER::default());
            let a = PdhAddEnglishCounterW(q, w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage"), 0, &mut util);
            let b = PdhAddEnglishCounterW(q, w!("\\GPU Adapter Memory(*)\\Dedicated Usage"), 0, &mut mem);
            if a != 0 || b != 0 {
                let _ = PdhCloseQuery(q);
                return None;
            }
            let _ = PdhCollectQueryData(q); // 1ª coleta: base para os contadores de taxa
            Some(Self { query: q, util, mem })
        }
    }

    /// Soma de todas as instâncias de `c` (após uma coleta).
    fn sum(c: PDH_HCOUNTER) -> Option<f64> {
        let (mut size, mut count) = (0u32, 0u32);
        // SAFETY: 1ª chamada só mede (buffer nulo); a 2ª escreve num buffer alinhado do tamanho pedido,
        // que vive até lermos os `count` itens.
        unsafe {
            if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut count, None) != PDH_MORE_DATA || size == 0 {
                return None;
            }
            let n = (size as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>());
            let mut buf: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = Vec::with_capacity(n);
            if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut count, Some(buf.as_mut_ptr())) != 0 {
                return None;
            }
            buf.set_len((count as usize).min(n));
            Some(buf.iter().filter(|i| i.FmtValue.CStatus == 0).map(|i| i.FmtValue.Anonymous.doubleValue).sum())
        }
    }

    fn read(&self) -> (Option<f32>, Option<Vram>) {
        // SAFETY: query nossa e viva.
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return (None, None);
        }
        let util = Self::sum(self.util).map(|v| (v / 100.0).clamp(0.0, 1.0) as f32);
        let mem = Self::sum(self.mem).map(|v| (v.max(0.0) as u64, None));
        (util, mem)
    }
}

impl Drop for Pdh {
    fn drop(&mut self) {
        // SAFETY: query aberta em `open`; fecha também os contadores.
        let _ = unsafe { PdhCloseQuery(self.query) };
    }
}

/// Amostrador com o estado entre leituras (CPU por delta, PDH/NVML abertos). Uma thread só.
pub struct Sampler {
    prev: Option<(u64, u64, u64)>,
    nvml: Option<Nvml>,
    pdh: Option<Pdh>,
}

impl Sampler {
    /// Abre o que existir (NVML, senão PDH). Barato o bastante para a thread de coleta.
    pub fn new() -> Self {
        let nvml = Nvml::load();
        let pdh = if nvml.is_none() { Pdh::open() } else { None };
        Self { prev: system_times(), nvml, pdh }
    }

    /// Lê tudo agora. `with_procs = false` repete `last` (WSL e apps): o snapshot de processos é o
    /// item mais caro.
    pub fn sample(&mut self, with_procs: bool, last: (Wsl, Apps)) -> Sample {
        let now = system_times();
        let cpu = match (self.prev, now) {
            (Some(p), Some(n)) => cpu_usage(p, n),
            _ => 0.0,
        };
        self.prev = now.or(self.prev);
        let (gpu, gpu_temp, vram) = match (&self.nvml, &self.pdh) {
            (Some(n), _) => n.read(),
            (None, Some(p)) => {
                let (u, m) = p.read();
                (u, None, m)
            }
            _ => (None, None, None),
        };
        let (wsl, apps) = if with_procs { procs() } else { last };
        Sample { cpu, ram: ram(), gpu, gpu_temp, vram, wsl, apps }
    }
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_from_deltas() {
        // 100 ticks no total (kernel inclui idle), 25 ociosos → 75%.
        assert!((cpu_usage((0, 0, 0), (25, 60, 40)) - 0.75).abs() < 1e-6);
        assert_eq!(cpu_usage((5, 5, 5), (5, 5, 5)), 0.0);
    }

    #[test]
    fn classifies_processes() {
        let (mut w, mut a) = (None, Apps::default());
        classify("vmmem", &mut w, &mut a, 1);
        assert_eq!(w, None, "vmmem pode ser outra VM: não é WSL");
        classify("vmmemWSL", &mut w, &mut a, 2);
        assert_eq!(w, Some(2));
        classify("studio64.exe", &mut w, &mut a, 4);
        classify("qemu-system-x86_64.exe", &mut w, &mut a, 5);
        classify("emulator.exe", &mut w, &mut a, 6);
        classify("qemu-system-", &mut w, &mut a, 7);
        assert!(a.studio && !a.adb);
        assert_eq!(&a.emulators[..3], &[5, 6, 0]);
    }

    #[test]
    fn live_sample_is_sane() {
        let mut s = Sampler::new();
        std::thread::sleep(std::time::Duration::from_millis(200));
        let a = s.sample(true, Default::default());
        assert!((0.0..=1.0).contains(&a.cpu));
        assert!(a.ram.1 > 0 && a.ram.0 <= a.ram.1);
        if let Some(g) = a.gpu {
            assert!((0.0..=1.0).contains(&g));
        }
        eprintln!("amostra: {a:?}");
    }
}
