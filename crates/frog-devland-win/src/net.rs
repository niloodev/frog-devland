//! HTTPS GET pelo WinHTTP do Windows (sem crate de rede, sem TLS próprio): só para o aviso e a
//! atualização de versão, que a pessoa liga (ADR 0008). Bloqueia (rede): fora da UI.
use windows::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
    WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
};
use std::time::{Duration, Instant};
use windows::core::{HSTRING, PCWSTR};

/// Handle do WinHTTP, fechado no `Drop`.
struct H(*mut core::ffi::c_void);

impl Drop for H {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: handle aberto por uma função do WinHTTP nesta struct; fechado uma vez.
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

fn ok(h: *mut core::ffi::c_void) -> Result<H, String> {
    if h.is_null() { Err(windows::core::Error::from_thread().message()) } else { Ok(H(h)) }
}

/// `GET https://<host><path>`: corpo (até `max` bytes) se o status for 200. `host` só `[a-z0-9.-]`.
pub fn https_get(host: &str, path: &str, accept: &str, max: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    https_read(host, path, accept, max as u64, Duration::from_secs(30), |b| {
        out.extend_from_slice(b);
        Ok(())
    })?;
    Ok(out)
}

/// Como [`https_get`], mas grava em `out` à medida que chega; devolve o total. Segue redirecionamento só para
/// outro HTTPS (padrão do WinHTTP).
pub fn https_download(host: &str, path: &str, out: &mut impl std::io::Write, max: u64) -> Result<u64, String> {
    https_read(host, path, "application/octet-stream", max, Duration::from_secs(600), |b| out.write_all(b).map_err(|e| e.to_string()))
}

fn https_read(host: &str, path: &str, accept: &str, max: u64, limit: Duration, mut sink: impl FnMut(&[u8]) -> Result<(), String>) -> Result<u64, String> {
    if host.is_empty() || !host.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-') || !path.starts_with('/') {
        return Err("endereço inválido".into());
    }
    // Os prazos do WinHTTP valem por operação; este, pela resposta inteira (servidor que pinga bytes).
    let until = Instant::now() + limit;
    let agent = HSTRING::from(format!("frog-devland/{}", env!("CARGO_PKG_VERSION")));
    let (h_host, h_path, h_get) = (HSTRING::from(host), HSTRING::from(path), HSTRING::from("GET"));
    let headers: Vec<u16> = format!("Accept: {accept}\r\n").encode_utf16().collect();
    // SAFETY: strings vivas durante as chamadas; cada handle tem dono (`H`) e é fechado na ordem inversa;
    // os buffers de leitura são locais e do tamanho informado.
    unsafe {
        let session = ok(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, 5_000, 5_000, 5_000, 10_000).map_err(|e| e.message())?;
        let conn = ok(WinHttpConnect(session.0, &h_host, INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let req = ok(WinHttpOpenRequest(conn.0, &h_get, &h_path, PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        WinHttpSendRequest(req.0, Some(&headers), None, 0, 0, 0).map_err(|e| e.message())?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut()).map_err(|e| e.message())?;
        let mut status = 0u32;
        let mut len = 4u32;
        let mut index = 0u32;
        WinHttpQueryHeaders(req.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some((&raw mut status).cast()), &mut len, &mut index).map_err(|e| e.message())?;
        if status != 200 {
            return Err(format!("HTTP {status}"));
        }
        let mut total = 0u64;
        // Um buffer só, reusado a cada leitura.
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            if Instant::now() > until {
                return Err("a resposta demorou demais".into());
            }
            let mut avail = 0u32;
            WinHttpQueryDataAvailable(req.0, &mut avail).map_err(|e| e.message())?;
            if avail == 0 {
                break;
            }
            let mut read = 0u32;
            WinHttpReadData(req.0, buf.as_mut_ptr().cast(), avail.min(buf.len() as u32), &mut read).map_err(|e| e.message())?;
            if read == 0 {
                break;
            }
            total += u64::from(read);
            if total > max {
                return Err("resposta grande demais".into());
            }
            sink(&buf[..read as usize])?;
        }
        Ok(total)
    }
}
