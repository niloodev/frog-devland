//! Serviços do Windows (aba Processos › Serviços): lista com estado e PID (`EnumServicesStatusExW`) e
//! iniciar/parar. Sem administrador a maioria nega: quem chama refaz pelo `sc.exe` elevado (UAC).
//! Bloqueia: fora da UI.
use windows::Win32::System::Services::{
    CloseServiceHandle, ControlService, ENUM_SERVICE_STATUS_PROCESSW, EnumServicesStatusExW, OpenSCManagerW, OpenServiceW, SC_ENUM_PROCESS_INFO, SC_HANDLE,
    SC_MANAGER_CONNECT, SC_MANAGER_ENUMERATE_SERVICE, SERVICE_ACCEPT_STOP, SERVICE_CONTROL_STOP, SERVICE_RUNNING, SERVICE_START, SERVICE_START_PENDING,
    SERVICE_STATE_ALL, SERVICE_STATUS, SERVICE_STOP, SERVICE_STOP_PENDING, SERVICE_STOPPED, SERVICE_WIN32, StartServiceW,
};
use windows::core::{HSTRING, PCWSTR};

/// Teto de serviços lidos.
const MAX_SERVICES: usize = 1024;
/// Teto do buffer da enumeração (bytes).
const MAX_BUF: usize = 4 << 20;

/// Estado de um serviço.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Em execução.
    Running,
    /// Parado.
    Stopped,
    /// Iniciando.
    Starting,
    /// Parando.
    Stopping,
    /// Pausado ou outro.
    Other,
}

/// Um serviço.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    /// Nome interno (`Spooler`).
    pub name: String,
    /// Nome de exibição ("Spooler de Impressão").
    pub display: String,
    /// Estado.
    pub state: State,
    /// PID (0 = parado).
    pub pid: u32,
    /// Aceita "parar" agora.
    pub stoppable: bool,
}

/// Handle do SCM/serviço, fechado no `Drop`.
struct Sc(SC_HANDLE);

impl Drop for Sc {
    fn drop(&mut self) {
        // SAFETY: handle aberto por `OpenSCManagerW`/`OpenServiceW` e fechado uma vez.
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}

fn manager(access: u32) -> windows::core::Result<Sc> {
    // SAFETY: máquina e banco locais (nulos); o handle vira `Sc` (fechado no Drop).
    unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), access) }.map(Sc)
}

/// Texto UTF-16 terminado em 0 apontado por `p` (até 512 chars). `p` nulo = vazio.
///
/// # Safety
/// `p` nulo ou apontando para texto terminado em 0 vivo durante a chamada.
unsafe fn wide(p: windows::core::PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: contrato da função; lê até o 0 com teto.
    unsafe {
        let mut n = 0usize;
        while n < 512 && *p.0.add(n) != 0 {
            n += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p.0, n))
    }
}

/// Todos os serviços Win32 (sem drivers), na ordem do SCM, até [`MAX_SERVICES`].
pub fn list() -> Vec<Service> {
    let Ok(scm) = manager(SC_MANAGER_ENUMERATE_SERVICE) else { return Vec::new() };
    let mut out = Vec::new();
    let mut resume = 0u32;
    // Buffer de u64 (alinhado para as structs com ponteiros); 256 KiB por rodada, cresce se pedir.
    let mut buf: Vec<u64> = vec![0; 32 * 1024];
    loop {
        let (mut needed, mut count) = (0u32, 0u32);
        // SAFETY: `bytes` cobre exatamente `buf` (vivo, alinhado a 8); `needed`/`count`/`resume` locais.
        let r = unsafe {
            let bytes = std::slice::from_raw_parts_mut(buf.as_mut_ptr().cast::<u8>(), buf.len() * 8);
            EnumServicesStatusExW(scm.0, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, Some(bytes), &mut needed, &mut count, Some(&mut resume), PCWSTR::null())
        };
        let n = (count as usize).min(buf.len() * 8 / size_of::<ENUM_SERVICE_STATUS_PROCESSW>());
        let items = buf.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>();
        for i in 0..n {
            // SAFETY: a API escreveu `count` structs no início de `buf` (conferido contra o tamanho); os
            // textos apontam para dentro de `buf`, vivo aqui.
            let s = unsafe { &*items.add(i) };
            let st = s.ServiceStatusProcess;
            let state = match st.dwCurrentState {
                SERVICE_RUNNING => State::Running,
                SERVICE_STOPPED => State::Stopped,
                SERVICE_START_PENDING => State::Starting,
                SERVICE_STOP_PENDING => State::Stopping,
                _ => State::Other,
            };
            // SAFETY: ver acima.
            let (name, display) = unsafe { (wide(s.lpServiceName), wide(s.lpDisplayName)) };
            out.push(Service { name, display, state, pid: st.dwProcessId, stoppable: st.dwControlsAccepted & SERVICE_ACCEPT_STOP != 0 });
        }
        if r.is_ok() || out.len() >= MAX_SERVICES {
            break;
        }
        // ERROR_MORE_DATA: continua do `resume`; buffer pequeno demais para um item, cresce (com teto).
        if n == 0 {
            let want = (needed as usize).div_ceil(8);
            if want <= buf.len() || want * 8 > MAX_BUF {
                break;
            }
            buf.resize(want, 0);
        }
    }
    out.truncate(MAX_SERVICES);
    out
}

/// Nome aceitável para mandar ao SCM ou ao `sc.exe`: 1–256 chars, sem controle, aspas nem barras. Puro.
pub fn valid_name(n: &str) -> bool {
    (1..=256).contains(&n.chars().count()) && !n.chars().any(|c| c.is_control() || matches!(c, '"' | '/' | '\\'))
}

/// Inicia (`start`) ou para o serviço `name` com o usuário atual. Sem permissão = `E_ACCESSDENIED`
/// (veja [`crate::tools::is_access_denied`]): refazer elevado com [`sc_exe`].
pub fn control(name: &str, start: bool) -> windows::core::Result<()> {
    if !valid_name(name) {
        return Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_INVALIDARG));
    }
    let scm = manager(SC_MANAGER_CONNECT)?;
    let n = HSTRING::from(name);
    // SAFETY: SCM aberto; nome vivo durante a chamada; o handle vira `Sc` (fechado no Drop); `st` local.
    unsafe {
        let svc = Sc(OpenServiceW(scm.0, &n, if start { SERVICE_START } else { SERVICE_STOP })?);
        if start {
            StartServiceW(svc.0, None)
        } else {
            let mut st = SERVICE_STATUS::default();
            ControlService(svc.0, SERVICE_CONTROL_STOP, &mut st)
        }
    }
}

/// `System32\sc.exe` (pela API), para refazer elevado: `sc start|stop <nome>`.
pub fn sc_exe() -> Option<std::path::PathBuf> {
    crate::system::windows_dir().map(|d| d.join(r"System32\sc.exe"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(valid_name("Spooler") && valid_name("MSSQL$SQLEXPRESS") && valid_name("Some Service_1.2"));
        assert!(!valid_name("") && !valid_name("a\"b") && !valid_name("a/b") && !valid_name("x\ny"));
    }

    #[test]
    fn live_list_is_sane() {
        let v = list();
        assert!(!v.is_empty(), "sempre há serviços");
        assert!(v.iter().any(|s| s.state == State::Running && s.pid != 0));
        assert!(v.iter().all(|s| !s.name.is_empty()));
    }
}
