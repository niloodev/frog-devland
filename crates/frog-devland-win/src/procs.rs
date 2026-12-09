//! Processos do Windows para a aba Processos (como o Gerenciador de Tarefas): CPU por delta de
//! `GetProcessTimes` e memória = working set privado (coluna "Memória" do Gerenciador). Sem evento no
//! sistema: quem usa chama [`ProcSampler::sample`] na thread de coleta (fora da UI).
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2};
use windows::Win32::System::Threading::{
    GetActiveProcessorCount, GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};

/// Um processo numa amostra.
#[derive(Debug, Clone, PartialEq)]
pub struct Proc {
    /// PID.
    pub pid: u32,
    /// Nome do executável (`chrome.exe`).
    pub name: String,
    /// Caminho completo, se o Windows deixar ler.
    pub exe: Option<PathBuf>,
    /// CPU (0..1 da máquina inteira) desde a amostra anterior.
    pub cpu: f32,
    /// Working set privado (bytes).
    pub mem: u64,
}

/// CPU (0..1) de `dt_ticks` (100 ns) de tempo de processo em `wall_ticks` de parede com `ncpu` núcleos. Puro.
pub fn cpu_share(dt_ticks: u64, wall_ticks: u64, ncpu: u32) -> f32 {
    let total = wall_ticks as f64 * f64::from(ncpu.max(1));
    if total <= 0.0 { 0.0 } else { (dt_ticks as f64 / total).clamp(0.0, 1.0) as f32 }
}

fn ticks(f: FILETIME) -> u64 {
    (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)
}

/// Chave estável de um processo: PID + instante de criação (PID reaproveitado é outro processo).
type Key = (u32, u64);

/// Amostrador com o estado entre leituras (tempos de CPU, caminhos em cache). Uma thread só.
pub struct ProcSampler {
    prev: HashMap<Key, u64>,
    paths: HashMap<Key, Option<PathBuf>>,
    at: Option<Instant>,
    ncpu: u32,
}

impl Default for ProcSampler {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcSampler {
    /// Novo (a 1ª amostra tem CPU 0: não há delta ainda).
    pub fn new() -> Self {
        // SAFETY: consulta pura. 0xFFFF = ALL_PROCESSOR_GROUPS.
        let ncpu = unsafe { GetActiveProcessorCount(0xFFFF) }.max(1);
        Self { prev: HashMap::new(), paths: HashMap::new(), at: None, ncpu }
    }

    /// Lê todos os processos agora (sem o PID 0). Sem acesso a um processo: entra com nome, CPU e memória 0.
    pub fn sample(&mut self) -> Vec<Proc> {
        let now = Instant::now();
        let wall = self.at.map_or(0, |t| (now.saturating_duration_since(t).as_nanos() / 100) as u64);
        self.at = Some(now);
        let mut out = Vec::with_capacity(400);
        let mut seen: HashMap<Key, u64> = HashMap::with_capacity(self.prev.len().max(256));
        for (pid, name) in snapshot() {
            let mut p = Proc { pid, name, exe: None, cpu: 0.0, mem: 0 };
            // SAFETY: handle aberto aqui e fechado logo abaixo, em todos os caminhos.
            if let Ok(h) = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
                if let Some((created, used)) = times(h) {
                    let key = (pid, created);
                    if let Some(before) = self.prev.get(&key)
                        && wall > 0
                    {
                        p.cpu = cpu_share(used.saturating_sub(*before), wall, self.ncpu);
                    }
                    seen.insert(key, used);
                    p.exe = self.paths.entry(key).or_insert_with(|| image_path(h)).clone();
                }
                p.mem = private_ws(h);
                // SAFETY: handle aberto acima.
                let _ = unsafe { CloseHandle(h) };
            }
            out.push(p);
        }
        // Caminhos só dos vivos (o cache não cresce com processos que já saíram).
        self.paths.retain(|k, _| seen.contains_key(k));
        self.prev = seen;
        out
    }
}

/// `(pid, nome)` de todos os processos (sem o PID 0), num snapshot.
pub(crate) fn snapshot() -> Vec<(u32, String)> {
    let mut out = Vec::with_capacity(400);
    // SAFETY: snapshot nosso, fechado no fim; `e` local com `dwSize` certo.
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            if e.th32ProcessID != 0 {
                let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                out.push((e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..n])));
            }
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

/// `(criação, kernel + user)` em ticks de 100 ns.
fn times(h: HANDLE) -> Option<(u64, u64)> {
    let (mut c, mut x, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: handle vivo do chamador; quatro FILETIME locais.
    unsafe { GetProcessTimes(h, &mut c, &mut x, &mut k, &mut u) }.ok()?;
    Some((ticks(c), ticks(k) + ticks(u)))
}

/// Working set privado (bytes; 0 se negado).
fn private_ws(h: HANDLE) -> u64 {
    let mut c = PROCESS_MEMORY_COUNTERS_EX2 { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
    // SAFETY: handle vivo do chamador; a struct EX2 começa com a base e `cb` diz o tamanho real.
    let ok = unsafe { GetProcessMemoryInfo(h, (&raw mut c).cast::<PROCESS_MEMORY_COUNTERS>(), c.cb) }.is_ok();
    if ok { c.PrivateWorkingSetSize as u64 } else { 0 }
}

/// Caminho do executável do processo `h`.
pub(crate) fn image_path(h: HANDLE) -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // SAFETY: handle vivo do chamador; buffer local com o tamanho informado.
    unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len) }.ok()?;
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())])))
}

/// Caminho do executável do processo `pid` (`None` sem acesso).
pub fn exe_of(pid: u32) -> Option<PathBuf> {
    // SAFETY: handle aberto e fechado aqui.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let p = image_path(h);
        let _ = CloseHandle(h);
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_of_machine() {
        // 1 s de CPU em 1 s de parede com 4 núcleos = 25%.
        assert!((cpu_share(10_000_000, 10_000_000, 4) - 0.25).abs() < 1e-6);
        assert_eq!(cpu_share(5, 0, 4), 0.0);
        assert_eq!(cpu_share(100, 10, 1), 1.0, "satura em 100%");
    }

    #[test]
    fn live_sample_has_self() {
        let mut s = ProcSampler::new();
        let _ = s.sample();
        std::thread::sleep(std::time::Duration::from_millis(100));
        let v = s.sample();
        let me = std::process::id();
        let p = v.iter().find(|p| p.pid == me).expect("o próprio processo aparece");
        assert!(p.mem > 0 && p.exe.is_some());
        assert!(v.iter().all(|p| (0.0..=1.0).contains(&p.cpu)));
    }
}
