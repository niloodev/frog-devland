//! Ponte stdio → MCP do Frog Devland, para agentes que rodam dentro do WSL: o agente chama este exe do
//! Windows pelo interop (`/mnt/c/.../frog-mcp-bridge.exe`), e ele repassa cada mensagem JSON-RPC (uma por
//! linha) para `http://127.0.0.1:<porta>/mcp`, do lado do Windows. Funciona com a rede padrão do WSL (NAT),
//! sem abrir o servidor para fora do loopback e sem mexer no `.wslconfig`. Porta e token vêm da config da
//! instância (`--instance <nome>`), lida pelo Windows. ADR 0007.
use std::io::{BufRead, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

/// Maior mensagem aceita em cada sentido (= `frog_devland_mcp::MAX_BODY`, conferido nos testes).
const MAX: usize = 16 * 1024 * 1024;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let inst = frog_devland_win::app::instance_arg(&args).ok().flatten();
    if frog_devland_win::app::set_instance(inst.as_deref()).is_err() {
        eprintln!("frog-mcp-bridge: --instance inválido");
        std::process::exit(2);
    }
    let Some(dir) = frog_devland_win::app::roaming_dir() else {
        eprintln!("frog-mcp-bridge: pasta do app indisponível");
        std::process::exit(2);
    };
    // A porta é a que o app usa de fato (instância de teste com a porta padrão = a de teste).
    let (port, token) = match frog_devland_config::load(&dir) {
        Ok(l) => (frog_devland_config::effective_mcp_port(&l.config.mcp, frog_devland_win::app::is_default()), l.config.mcp.token),
        Err(e) => {
            eprintln!("frog-mcp-bridge: config: {}", e.join(" | "));
            std::process::exit(2);
        }
    };
    let mut input = std::io::stdin().lock();
    let mut out = std::io::stdout().lock();
    let mut buf = Vec::new();
    while let Some(line) = next_line(&mut input, &mut buf, MAX) {
        let Some(line) = line else {
            eprintln!("frog-mcp-bridge: mensagem grande demais");
            continue;
        };
        if line.is_empty() {
            continue;
        }
        match post(port, &token, line) {
            Ok(Some(body)) => {
                let _ = out.write_all(&body);
                let _ = out.write_all(b"\n");
                let _ = out.flush();
            }
            // 202: notificação, sem resposta.
            Ok(None) => {}
            Err(e) => eprintln!("frog-mcp-bridge: {e} (o Frog Devland está aberto com o MCP ligado?)"),
        }
    }
}

/// Próxima linha (sem o `\n` e os espaços das pontas), lida com teto: nunca guarda mais que `max` + 1 bytes.
/// `None` no fim da entrada; `Some(None)` = linha acima do teto (descartada até o `\n`).
fn next_line<'b>(r: &mut impl BufRead, buf: &'b mut Vec<u8>, max: usize) -> Option<Option<&'b [u8]>> {
    buf.clear();
    match Read::take(&mut *r, max as u64 + 1).read_until(b'\n', buf) {
        Ok(0) | Err(_) => return None,
        Ok(_) => {}
    }
    if buf.last() != Some(&b'\n') && buf.len() > max {
        return skip_line(r).then_some(None);
    }
    Some(Some(buf.trim_ascii()))
}

/// Descarta o resto da linha atual sem guardá-la; `false` no fim da entrada.
fn skip_line(r: &mut impl BufRead) -> bool {
    loop {
        let (done, n) = match r.fill_buf() {
            Ok([]) | Err(_) => return false,
            Ok(b) => b.iter().position(|c| *c == b'\n').map_or((false, b.len()), |i| (true, i + 1)),
        };
        r.consume(n);
        if done {
            return true;
        }
    }
}

/// `POST /mcp` em `127.0.0.1:port`; `Some(corpo)` com 200, `None` com 202.
fn post(port: u16, token: &str, body: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let mut s = TcpStream::connect(("127.0.0.1", port)).map_err(|e| format!("porta {port}: {e}"))?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(60)));
    s.write_all(request(port, token, body).as_bytes()).and_then(|()| s.write_all(body)).map_err(|e| e.to_string())?;
    let mut resp = Vec::new();
    s.take(MAX as u64 + 16 * 1024).read_to_end(&mut resp).map_err(|e| e.to_string())?;
    parse(&resp)
}

/// Cabeçalho HTTP/1.1 (o corpo vai em seguida). Puro.
fn request(port: u16, token: &str, body: &[u8]) -> String {
    let auth = if token.is_empty() { String::new() } else { format!("Authorization: Bearer {token}\r\n") };
    format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\n{auth}Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
}

/// Resposta HTTP → corpo. Puro.
fn parse(resp: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let split = resp.windows(4).position(|w| w == b"\r\n\r\n").ok_or("resposta sem cabeçalho")?;
    let head = String::from_utf8_lossy(&resp[..split]);
    let code: u16 = head.split_whitespace().nth(1).and_then(|c| c.parse().ok()).ok_or("resposta sem status")?;
    let body = resp[split + 4..].to_vec();
    match code {
        200 => Ok(Some(body)),
        202 => Ok(None),
        401 => Err("token recusado".into()),
        c => Err(format!("HTTP {c}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_and_response() {
        let r = request(7457, "abc", b"{}");
        assert!(r.starts_with("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:7457\r\n") && r.contains("Authorization: Bearer abc\r\n") && r.contains("Content-Length: 2\r\n"));
        assert!(!request(7457, "", b"{}").contains("Authorization"));
        assert_eq!(parse(b"HTTP/1.1 200 OK\r\nContent-Type: x\r\n\r\n{\"ok\":1}").unwrap(), Some(b"{\"ok\":1}".to_vec()));
        assert_eq!(parse(b"HTTP/1.1 202 Accepted\r\n\r\n").unwrap(), None);
        assert!(parse(b"HTTP/1.1 401 Unauthorized\r\n\r\n").is_err());
    }

    #[test]
    fn same_ceiling_as_the_server() {
        assert_eq!(MAX, frog_devland_mcp::MAX_BODY);
    }

    #[test]
    fn lines_have_a_ceiling() {
        let mut r = std::io::BufReader::with_capacity(4, &b"abc\r\n0123456789\n  \nfim"[..]);
        let mut buf = Vec::new();
        assert_eq!(next_line(&mut r, &mut buf, 5), Some(Some(&b"abc"[..])));
        assert_eq!(next_line(&mut r, &mut buf, 5), Some(None), "acima do teto: descartada");
        assert_eq!(next_line(&mut r, &mut buf, 5), Some(Some(&b""[..])));
        assert_eq!(next_line(&mut r, &mut buf, 5), Some(Some(&b"fim"[..])), "a linha seguinte continua inteira");
        assert_eq!(next_line(&mut r, &mut buf, 5), None);
        assert!(buf.capacity() < 64, "nunca guardou a linha grande");
    }
}
