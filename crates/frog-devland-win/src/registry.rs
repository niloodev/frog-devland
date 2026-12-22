//! Registro do usuário: iniciar com o Windows (`HKCU\…\Run`), distros do WSL (`HKCU\…\Lxss`) e
//! variáveis de ambiente atuais (`HKCU\Environment` + sistema), lidas na hora (não as herdadas).
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegDeleteValueW,
    RegEnumKeyExW, RegEnumValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::core::{HSTRING, PCWSTR};

/// Chave aberta, fechada no `Drop`.
struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: chave aberta por `open` nesta struct; fechada uma vez.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn open(root: HKEY, path: &str, access: windows::Win32::System::Registry::REG_SAM_FLAGS) -> Option<Key> {
    let mut h = HKEY::default();
    let p = HSTRING::from(path);
    // SAFETY: `p` vive durante a chamada; `h` local recebe a chave.
    (unsafe { RegOpenKeyExW(root, &p, Some(0), access, &mut h) } == ERROR_SUCCESS).then_some(Key(h))
}

fn wide_to_string(buf: &[u16]) -> String {
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..n])
}

/// Valor de texto (`REG_SZ`/`REG_EXPAND_SZ`, este expandido) de `name` (`None` = padrão). Até 32 K chars.
fn read_string(k: &Key, name: Option<&str>) -> Option<String> {
    let n = name.map(HSTRING::from);
    let pn = n.as_ref().map_or(PCWSTR::null(), |s| PCWSTR(s.as_ptr()));
    let mut ty = REG_VALUE_TYPE::default();
    let mut len = 0u32;
    // SAFETY: consulta só o tamanho (buffer nulo); `ty`/`len` locais.
    if unsafe { RegQueryValueExW(k.0, pn, None, Some(&mut ty), None, Some(&mut len)) } != ERROR_SUCCESS || len > 65_536 {
        return None;
    }
    if ty != REG_SZ && ty != REG_EXPAND_SZ {
        return None;
    }
    let mut buf = vec![0u16; (len as usize).div_ceil(2) + 1];
    let mut bytes = (buf.len() * 2) as u32;
    // SAFETY: `buf` tem `bytes` bytes graváveis; o resultado não precisa terminar em 0 (tratado acima).
    if unsafe { RegQueryValueExW(k.0, pn, None, Some(&mut ty), Some(buf.as_mut_ptr().cast()), Some(&mut bytes)) } != ERROR_SUCCESS {
        return None;
    }
    let s = wide_to_string(&buf);
    Some(if ty == REG_EXPAND_SZ { expand(&s) } else { s })
}

/// `%VAR%` expandido pelo ambiente atual (`ExpandEnvironmentStringsW`).
fn expand(s: &str) -> String {
    use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
    let src = HSTRING::from(s);
    let mut buf = vec![0u16; 32_768];
    // SAFETY: `src` vive durante a chamada; `buf` local com o tamanho informado pelo slice.
    let n = unsafe { ExpandEnvironmentStringsW(&src, Some(&mut buf)) } as usize;
    if n == 0 || n > buf.len() { s.to_owned() } else { wide_to_string(&buf[..n]) }
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Nome do valor em `Run` (por instância: [`crate::app::run_name`]).
fn run_name() -> &'static str {
    crate::app::run_name()
}

/// Iniciar com o Windows está ligado (valor em `HKCU\…\Run`).
pub fn autostart_enabled() -> bool {
    open(HKEY_CURRENT_USER, RUN, KEY_READ).and_then(|k| read_string(&k, Some(run_name()))).is_some()
}

/// O valor de `Run` é o nosso (mesmo programa e mesma instância), mas de outra pasta. Puro.
fn run_moved(value: &str, exe: &Path, suffix: &str) -> bool {
    let Some((old, args)) = value.trim().strip_prefix('"').and_then(|v| v.split_once('"')) else { return false };
    let old = Path::new(old);
    let same_name = matches!((old.file_name(), exe.file_name()), (Some(a), Some(b)) if a.eq_ignore_ascii_case(b));
    same_name && args.trim() == suffix.trim() && !old.as_os_str().eq_ignore_ascii_case(exe.as_os_str())
}

/// O app mudou de pasta (versão nova): o iniciar com o Windows, se ligado, passa a abrir o exe de agora.
/// Devolve se trocou.
pub fn autostart_follow_app() -> windows::core::Result<bool> {
    let value = open(HKEY_CURRENT_USER, RUN, KEY_READ).and_then(|k| read_string(&k, Some(run_name())));
    let exe = std::env::current_exe().map_err(|_| windows::core::Error::from_thread())?;
    if !value.is_some_and(|v| run_moved(&v, &exe, &crate::app::instance_suffix())) {
        return Ok(false);
    }
    set_autostart(true).map(|()| true)
}

/// Liga (com o exe atual, entre aspas) ou desliga o iniciar com o Windows.
pub fn set_autostart(on: bool) -> windows::core::Result<()> {
    let k = open(HKEY_CURRENT_USER, RUN, KEY_SET_VALUE).ok_or_else(windows::core::Error::from_thread)?;
    let name = HSTRING::from(run_name());
    if on {
        let exe = std::env::current_exe().map_err(|_| windows::core::Error::from_thread())?;
        let cmd: Vec<u16> = format!("\"{}\"{}", exe.display(), crate::app::instance_suffix()).encode_utf16().chain(Some(0)).collect();
        // SAFETY: bytes de uma string UTF-16 terminada em 0, vivos durante a chamada.
        let bytes = unsafe { std::slice::from_raw_parts(cmd.as_ptr().cast::<u8>(), cmd.len() * 2) };
        // SAFETY: chave aberta para escrita; nome e dados válidos durante a chamada.
        unsafe { RegSetValueExW(k.0, &name, Some(0), REG_SZ, Some(bytes)) }.ok()
    } else {
        // SAFETY: chave aberta para escrita; apagar valor ausente devolve erro, ignorado.
        let _ = unsafe { RegDeleteValueW(k.0, &name) };
        Ok(())
    }
}

/// Distro do WSL registrada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Distro {
    /// Nome (`wsl -l`).
    pub name: String,
    /// Pasta do disco (`ext4.vhdx`).
    pub base: PathBuf,
    /// Versão do WSL (1 ou 2; 2 se ausente).
    pub version: u8,
    /// É a distro padrão (`DefaultDistribution`).
    pub default: bool,
}

/// Onde ler um valor do registro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hive {
    /// `HKEY_CURRENT_USER`.
    User,
    /// `HKEY_LOCAL_MACHINE`.
    Machine,
}

/// Valor de texto `name` (`None` = padrão) da chave `path` (só leitura). Detecção de programas instalados.
pub fn string_value(hive: Hive, path: &str, name: Option<&str>) -> Option<String> {
    let root = match hive {
        Hive::User => HKEY_CURRENT_USER,
        Hive::Machine => HKEY_LOCAL_MACHINE,
    };
    read_string(&open(root, path, KEY_READ)?, name)
}

/// Nomes das subchaves de `path` (só leitura), até `max`. Chave ausente = vazio.
pub fn subkeys(hive: Hive, path: &str, max: u32) -> Vec<String> {
    let root = match hive {
        Hive::User => HKEY_CURRENT_USER,
        Hive::Machine => HKEY_LOCAL_MACHINE,
    };
    let Some(k) = open(root, path, KEY_READ) else { return Vec::new() };
    let mut out = Vec::new();
    for i in 0..max {
        // Nome de chave: até 255 chars. Erro que não seja "fim" pula a chave (não corta a lista).
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        // SAFETY: `buf`/`len` locais (o tamanho em chars); o índice só avança até a API devolver "fim".
        match unsafe { RegEnumKeyExW(k.0, i, Some(windows::core::PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) } {
            ERROR_SUCCESS => out.push(wide_to_string(&buf[..(len as usize).min(buf.len())])),
            windows::Win32::Foundation::ERROR_NO_MORE_ITEMS => break,
            _ => continue,
        }
    }
    out
}

/// Valor `REG_DWORD` de `name`.
fn read_dword(k: &Key, name: &str) -> Option<u32> {
    let n = HSTRING::from(name);
    let mut v = 0u32;
    let mut len = 4u32;
    let mut ty = REG_VALUE_TYPE::default();
    // SAFETY: `v` tem 4 bytes graváveis (`len`); nome vivo durante a chamada.
    let ok = unsafe { RegQueryValueExW(k.0, PCWSTR(n.as_ptr()), None, Some(&mut ty), Some((&raw mut v).cast()), Some(&mut len)) } == ERROR_SUCCESS;
    (ok && ty == windows::Win32::System::Registry::REG_DWORD && len == 4).then_some(v)
}

/// Distros do WSL do usuário (`HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss\{guid}`), até 32.
pub fn wsl_distros() -> Vec<Distro> {
    let Some(root) = open(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Lxss", KEY_READ) else { return Vec::new() };
    let default = read_string(&root, Some("DefaultDistribution"));
    let mut out = Vec::new();
    for i in 0..32u32 {
        let mut buf = [0u16; 128];
        let mut len = buf.len() as u32;
        // SAFETY: `buf`/`len` locais; o índice só avança até a API devolver erro.
        if unsafe { RegEnumKeyExW(root.0, i, Some(windows::core::PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) } != ERROR_SUCCESS {
            break;
        }
        let guid = wide_to_string(&buf[..len as usize]);
        let sub = format!(r"Software\Microsoft\Windows\CurrentVersion\Lxss\{guid}");
        let Some(k) = open(HKEY_CURRENT_USER, &sub, KEY_READ) else { continue };
        if let (Some(name), Some(base)) = (read_string(&k, Some("DistributionName")), read_string(&k, Some("BasePath"))) {
            // `BasePath` pode vir como `\\?\C:\…`.
            let base = base.strip_prefix(r"\\?\").unwrap_or(&base).to_owned();
            let version = read_dword(&k, "Version").map_or(2, |v| if v == 1 { 1 } else { 2 });
            out.push(Distro { name, base: PathBuf::from(base), version, default: default.as_deref().is_some_and(|d| d.eq_ignore_ascii_case(&guid)) });
        }
    }
    out
}

/// Variáveis de ambiente atuais (usuário sobrepõe sistema; `PATH` = sistema + usuário), lidas do registro.
pub fn environment() -> Vec<(String, String)> {
    let mut map: std::collections::BTreeMap<String, (String, String)> = std::collections::BTreeMap::new();
    let sources = [
        (HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment"),
        (HKEY_CURRENT_USER, "Environment"),
    ];
    for (root, path) in sources {
        let Some(k) = open(root, path, KEY_READ) else { continue };
        for i in 0..512u32 {
            let mut name = [0u16; 256];
            let mut nlen = name.len() as u32;
            // SAFETY: buffers locais; só lê o nome (dados lidos depois por `read_string`).
            if unsafe { RegEnumValueW(k.0, i, Some(windows::core::PWSTR(name.as_mut_ptr())), &mut nlen, None, None, None, None) } != ERROR_SUCCESS {
                break;
            }
            let n = wide_to_string(&name[..nlen as usize]);
            let Some(v) = read_string(&k, Some(&n)) else { continue };
            let key = n.to_uppercase();
            match map.get_mut(&key) {
                Some((_, old)) if key == "PATH" => *old = format!("{old};{v}"),
                Some(e) => *e = (n, v),
                None => {
                    map.insert(key, (n, v));
                }
            }
        }
    }
    map.into_values().collect()
}

/// `ExecutablePath` dos apps que já puseram ícone na bandeja (`HKCU\Control Panel\NotifyIconSettings`,
/// Windows 11), como está (pode começar com `{GUID}` de pasta conhecida), até 256.
pub fn tray_executables() -> Vec<String> {
    const ROOT: &str = r"Control Panel\NotifyIconSettings";
    let Some(root) = open(HKEY_CURRENT_USER, ROOT, KEY_READ) else { return Vec::new() };
    let mut out = Vec::new();
    for i in 0..256u32 {
        // Nome de chave: até 255 chars. Erro que não seja "fim" pula a chave (não corta a lista).
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        // SAFETY: `buf`/`len` locais; o índice só avança até a API devolver "fim".
        match unsafe { RegEnumKeyExW(root.0, i, Some(windows::core::PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) } {
            ERROR_SUCCESS => {}
            windows::Win32::Foundation::ERROR_NO_MORE_ITEMS => break,
            _ => continue,
        }
        let sub = format!(r"{ROOT}\{}", wide_to_string(&buf[..(len as usize).min(buf.len())]));
        if let Some(p) = open(HKEY_CURRENT_USER, &sub, KEY_READ).and_then(|k| read_string(&k, Some("ExecutablePath"))) {
            out.push(p);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autostart_moves_only_our_own_entry() {
        let exe = Path::new(r"C:\v2\frog-devland.exe");
        assert!(run_moved(r#""C:\v1\frog-devland.exe""#, exe, ""), "pasta da versão anterior");
        assert!(!run_moved(r#""c:\V2\Frog-Devland.exe""#, exe, ""), "já é esta");
        assert!(!run_moved(r#""C:\v1\outro.exe""#, exe, ""));
        assert!(!run_moved(r#""C:\v1\frog-devland.exe" --instance dev"#, exe, ""), "outra instância");
        assert!(run_moved(r#""C:\v1\frog-devland.exe" --instance dev"#, exe, " --instance dev"));
        assert!(!run_moved("", exe, ""));
    }

    #[test]
    fn subkeys_lists_and_tolerates_missing() {
        // `HKCU\Software\Microsoft` existe em todo Windows.
        assert!(subkeys(Hive::User, "Software", 4096).iter().any(|k| k.eq_ignore_ascii_case("Microsoft")));
        assert!(subkeys(Hive::User, r"Software\frog-devland-nao-existe", 16).is_empty());
        assert!(subkeys(Hive::User, "Software", 1).len() <= 1);
    }
}
