//! Ferramentas do sistema para a ilha Dev: escolher pasta (diálogo do Windows), achar um `.exe` no PATH
//! (`SearchPathW`) e ler a versão do recurso do arquivo (sem executar nada), portas TCP em escuta com o
//! PID dono, encerrar um processo e rodar um `.exe` elevado (UAC) esperando o fim. Tudo bloqueia: fora da UI.
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::core::{HSTRING, PCWSTR};

/// Diálogo "Escolher pasta" do Windows (começa em `start`). `None` = cancelou/erro. Chamar numa thread
/// com COM STA (ver [`crate::launch::com_sta`]).
pub fn pick_folder(title: &str, start: Option<&Path>) -> Option<PathBuf> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
    use windows::Win32::UI::Shell::{FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH};
    // SAFETY: objetos COM criados e usados nesta thread (STA do chamador); strings vivas durante as
    // chamadas; o texto devolvido por GetDisplayName é liberado com CoTaskMemFree.
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = d.GetOptions().ok()?;
        d.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        let t = HSTRING::from(title);
        let _ = d.SetTitle(&t);
        if let Some(s) = start.filter(|p| p.is_dir()) {
            let p = HSTRING::from(s.as_os_str());
            if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&p, None) {
                let _ = d.SetFolder(&item);
            }
        }
        d.Show(None).ok()?;
        let item = d.GetResult().ok()?;
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

/// Caminho de `exe` (ex.: `git.exe`) pelo PATH do sistema (`SearchPathW`); só `.exe`.
pub fn search_path(exe: &str) -> Option<PathBuf> {
    use windows::Win32::Storage::FileSystem::SearchPathW;
    if !exe.to_ascii_lowercase().ends_with(".exe") || exe.contains(['\\', '/', ':']) {
        return None;
    }
    let name = HSTRING::from(exe);
    let mut buf = vec![0u16; 1024];
    // SAFETY: `name` vivo; `buf` local com o tamanho do slice.
    let n = unsafe { SearchPathW(PCWSTR::null(), &name, PCWSTR::null(), Some(&mut buf), None) } as usize;
    (n > 0 && n < buf.len()).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..n])))
}

/// Bytes realmente ocupados no disco (`GetCompressedFileSizeW`: menor que o tamanho em arquivos esparsos).
pub fn allocated_size(p: &Path) -> Option<u64> {
    use windows::Win32::Foundation::{GetLastError, NO_ERROR};
    use windows::Win32::Storage::FileSystem::GetCompressedFileSizeW;
    let path = HSTRING::from(p.as_os_str());
    let mut hi = 0u32;
    // SAFETY: `path` vivo durante a chamada; `hi` local recebe a parte alta.
    let lo = unsafe { GetCompressedFileSizeW(&path, Some(&mut hi)) };
    // 0xFFFFFFFF só é erro se o GetLastError disser (pode ser a parte baixa válida).
    // SAFETY: lê o erro da thread logo após a chamada.
    if lo == u32::MAX && unsafe { GetLastError() } != NO_ERROR {
        return None;
    }
    Some((u64::from(hi) << 32) | u64::from(lo))
}

/// Espaço (livre para o usuário, total) do volume de `p` (`GetDiskFreeSpaceExW`).
pub fn disk_space(p: &Path) -> Option<(u64, u64)> {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let path = HSTRING::from(p.as_os_str());
    let (mut free, mut total) = (0u64, 0u64);
    // SAFETY: `path` vivo durante a chamada; os ponteiros apontam para `u64` locais.
    unsafe { GetDiskFreeSpaceExW(&path, Some(&mut free), Some(&mut total), None) }.ok()?;
    Some((free, total))
}

/// Versão do produto do recurso do arquivo (`VS_FIXEDFILEINFO`, "a.b.c"); `None` sem recurso.
pub fn file_version(p: &Path) -> Option<String> {
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW};
    let path = HSTRING::from(p.as_os_str());
    // SAFETY: consulta de tamanho; depois cópia para `buf` (do tamanho informado) e leitura do bloco
    // raiz, cujo ponteiro aponta para dentro de `buf` (vivo até o fim) e tem o tamanho conferido.
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 || size > 1 << 20 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        GetFileVersionInfoW(&path, None, size, buf.as_mut_ptr().cast()).ok()?;
        let mut ptr = std::ptr::null_mut();
        let mut len = 0u32;
        if !VerQueryValueW(buf.as_ptr().cast(), windows::core::w!("\\"), &mut ptr, &mut len).as_bool() || (len as usize) < size_of::<VS_FIXEDFILEINFO>() || ptr.is_null() {
            return None;
        }
        let fi = ptr.cast::<VS_FIXEDFILEINFO>().read_unaligned();
        let (ms, ls) = (fi.dwProductVersionMS, fi.dwProductVersionLS);
        (ms != 0 || ls != 0).then(|| format!("{}.{}.{}", ms >> 16, ms & 0xFFFF, ls >> 16))
    }
}

/// Descrição do arquivo (`FileDescription` do recurso de versão, ex.: "Google Chrome"), na 1ª tradução
/// declarada; `None` sem recurso ou vazia. Até 128 caracteres.
pub fn file_description(p: &Path) -> Option<String> {
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    // Só `.exe` local: caminho de rede faria o Windows ir ao servidor SMB (hash NTLM, travar a thread).
    if !crate::launch::path_ok(p) {
        return None;
    }
    let path = HSTRING::from(p.as_os_str());
    // SAFETY: como em `file_version`: `buf` vive até o fim; cada ponteiro devolvido por `VerQueryValueW`
    // aponta para dentro dele e é lido só até o tamanho informado (conferido contra o fim do buffer).
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 || size > 1 << 20 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        GetFileVersionInfoW(&path, None, size, buf.as_mut_ptr().cast()).ok()?;
        let (start, end) = (buf.as_ptr() as usize, buf.as_ptr() as usize + buf.len());
        let mut ptr = std::ptr::null_mut();
        let mut len = 0u32;
        if !VerQueryValueW(buf.as_ptr().cast(), windows::core::w!("\\VarFileInfo\\Translation"), &mut ptr, &mut len).as_bool() || len < 4 || ptr.is_null() {
            return None;
        }
        if (ptr as usize) < start || ptr as usize + 4 > end {
            return None;
        }
        let lang = ptr.cast::<u16>().read_unaligned();
        let cp = ptr.cast::<u16>().add(1).read_unaligned();
        let key = HSTRING::from(format!("\\StringFileInfo\\{lang:04x}{cp:04x}\\FileDescription"));
        if !VerQueryValueW(buf.as_ptr().cast(), &key, &mut ptr, &mut len).as_bool() || len == 0 || ptr.is_null() {
            return None;
        }
        let n = (len as usize).min(128);
        if (ptr as usize) < start || ptr as usize + n * 2 > end {
            return None;
        }
        // Lido unidade a unidade (o buffer de bytes não garante alinhamento de u16).
        let chars: Vec<u16> = (0..n).map(|i| ptr.cast::<u16>().add(i).read_unaligned()).collect();
        let z = chars.iter().position(|&c| c == 0).unwrap_or(n);
        let s = String::from_utf16_lossy(&chars[..z]).trim().to_owned();
        (!s.is_empty()).then_some(s)
    }
}

/// Portas TCP (IPv4 e IPv6) em escuta: `(porta, pid)`, sem repetir, até 256.
pub fn listening_ports() -> Vec<(u16, u32)> {
    use windows::Win32::NetworkManagement::IpHelper::{GetExtendedTcpTable, MIB_TCP_STATE_LISTEN, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER};
    use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6};
    let mut out: Vec<(u16, u32)> = Vec::new();
    for (af, row) in [(AF_INET.0 as u32, size_of::<MIB_TCPROW_OWNER_PID>()), (AF_INET6.0 as u32, size_of::<MIB_TCP6ROW_OWNER_PID>())] {
        let mut size = 0u32;
        // SAFETY: 1ª chamada só pede o tamanho (buffer nulo).
        let _ = unsafe { GetExtendedTcpTable(None, &mut size, false, af, TCP_TABLE_OWNER_PID_LISTENER, 0) };
        if size == 0 || size > 4 << 20 {
            continue;
        }
        // Buffer alinhado a u32 (as linhas são DWORDs).
        let mut buf = vec![0u32; (size as usize).div_ceil(4)];
        // SAFETY: `buf` tem `size` bytes, alinhado; a API escreve a tabela nele.
        if unsafe { GetExtendedTcpTable(Some(buf.as_mut_ptr().cast()), &mut size, false, af, TCP_TABLE_OWNER_PID_LISTENER, 0) } != 0 {
            continue;
        }
        let n = buf[0] as usize;
        let base = buf.as_ptr().cast::<u8>();
        // Linhas logo após o contador (DWORD; IPv6 também alinha em 4).
        let avail = (size as usize).saturating_sub(4) / row;
        for i in 0..n.min(avail) {
            // SAFETY: `i < avail` garante que a linha cabe nos `size` bytes escritos; leitura sem
            // exigir alinhamento.
            let (port, pid, state) = unsafe {
                let p = base.add(4 + i * row);
                if af == AF_INET.0 as u32 {
                    let r = p.cast::<MIB_TCPROW_OWNER_PID>().read_unaligned();
                    (r.dwLocalPort, r.dwOwningPid, r.dwState)
                } else {
                    let r = p.cast::<MIB_TCP6ROW_OWNER_PID>().read_unaligned();
                    (r.dwLocalPort, r.dwOwningPid, r.dwState)
                }
            };
            if state != MIB_TCP_STATE_LISTEN.0 as u32 {
                continue;
            }
            // Porta em ordem de rede nos 16 bits baixos.
            let port = u16::from_be(port as u16);
            if !out.iter().any(|(p, _)| *p == port) && out.len() < 256 {
                out.push((port, pid));
            }
        }
    }
    out.sort_unstable();
    out
}

/// Ctrl apertado agora? Lido do teclado (vale com a ilha sem foco).
pub fn ctrl_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
    // SAFETY: só consulta o estado de uma tecla.
    unsafe { GetAsyncKeyState(i32::from(VK_CONTROL.0)) < 0 }
}

/// Erro de acesso negado (ex.: encerrar processo de administrador sem elevação).
pub fn is_access_denied(e: &windows::core::Error) -> bool {
    e.code() == windows::Win32::Foundation::E_ACCESSDENIED
}

/// Encerra o processo `pid` só se o executável ainda for `expected` (ex.: `node.exe`): um PID
/// reaproveitado por outro programa não é morto. Nunca o próprio, PID 0/4 nem processo crítico (`IsProcessCritical`).
pub fn kill(pid: u32, expected: &str) -> windows::core::Result<()> {
    use windows::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess,
    };
    let invalid = || windows::core::Error::from_hresult(windows::Win32::Foundation::E_INVALIDARG);
    // SAFETY: consulta pura.
    if pid <= 4 || pid == unsafe { GetCurrentProcessId() } {
        return Err(invalid());
    }
    // SAFETY: handle aberto aqui e fechado em todos os caminhos; o nome vai para um buffer local com o
    // tamanho informado.
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid)?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let same = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok() && {
            let full = String::from_utf16_lossy(&buf[..len as usize]);
            full.rsplit('\\').next().is_some_and(|n| n.eq_ignore_ascii_case(expected))
        };
        // Processo crítico (encerrar = tela azul / sessão derrubada): nunca, mesmo elevado.
        let mut critical = windows::core::BOOL(0);
        let crit = windows::Win32::System::Threading::IsProcessCritical(h, &mut critical).is_err() || critical.as_bool();
        let r = if same && !crit { TerminateProcess(h, 1) } else { Err(invalid()) };
        let _ = CloseHandle(h);
        r
    }
}

/// Roda `exe args` elevado (UAC, verbo "runas"), sem janela, e espera terminar: código de saída.
/// Só `.exe` absoluto e local. Chamar numa thread com COM STA.
pub fn run_elevated_wait(exe: &Path, args: &[&str]) -> windows::core::Result<u32> {
    use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
    use windows::Win32::UI::Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    let s = exe.as_os_str().to_string_lossy();
    let invalid = || windows::core::Error::from_hresult(windows::Win32::Foundation::E_INVALIDARG);
    if !exe.is_absolute() || s.starts_with("\\\\") || !exe.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) {
        return Err(invalid());
    }
    let params: String = args.iter().map(|a| crate::launch::quote_arg(a)).collect::<Vec<_>>().join(" ");
    if params.contains('\0') || s.contains('\0') {
        return Err(invalid());
    }
    let (file, params) = (HSTRING::from(s.as_ref()), HSTRING::from(params));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: windows::core::w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: `info` local com cbSize certo e strings vivas; o hProcess devolvido é esperado e fechado.
    unsafe {
        ShellExecuteExW(&mut info)?;
        let h: HANDLE = info.hProcess;
        // Sem handle não dá para saber se rodou: erro (quem chama não pode tratar como sucesso).
        if h.is_invalid() {
            return Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_UNEXPECTED));
        }
        WaitForSingleObject(h, INFINITE);
        let mut code = 0u32;
        let _ = GetExitCodeProcess(h, &mut code);
        let _ = CloseHandle(h);
        Ok(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocated() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        assert!(allocated_size(&p).is_some_and(|n| n > 0));
        assert_eq!(allocated_size(Path::new(r"C:\nao\existe\x.vhdx")), None);
    }

    #[test]
    fn disk() {
        let (free, total) = disk_space(Path::new(env!("CARGO_MANIFEST_DIR"))).expect("volume do repo");
        assert!(total > 0 && free <= total);
        assert_eq!(disk_space(Path::new(r"Q:\nao\existe")), None);
    }

    #[test]
    fn finds_system_exe_and_version() {
        let p = search_path("notepad.exe").expect("notepad no PATH");
        assert!(file_version(&p).is_some());
        assert!(search_path("..\\x.exe").is_none());
    }

    #[test]
    fn lists_ports() {
        // Sempre há algo em escuta no Windows (ex.: RPC 135).
        assert!(!listening_ports().is_empty());
    }
}
