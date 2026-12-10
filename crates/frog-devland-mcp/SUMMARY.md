# frog-devland-mcp — resumo
Servidor MCP local. Sem `unsafe`; não conhece a UI: as ferramentas vêm de um `Provider` (o app).

| Item | Forma | Nota |
|---|---|---|
| `start(port, Arc<dyn Provider>) -> Server` | `tiny_http` em `127.0.0.1:port`: thread `devland-mcp` (atende em série) + aceite e pool mínimo do `tiny_http` (~5 threads paradas, sem CPU) | `Drop` destrava o `accept` e espera a thread |
| `Provider::{tools, call}` | esquemas JSON / `Content::{Json, Png}` | `call` roda na thread do servidor e pode bloquear |
| `handle(p, body)` | JSON-RPC 2.0: `initialize` (versões 2025-06-18, 2025-03-26, 2024-11-05), `ping`, `tools/list`, `tools/call`, notificações → 202 | sem lotes; ferramenta desconhecida → -32602; erro da ferramenta → `isError: true` |
| `allowed(host, origin, port)` | `Host` = `127.0.0.1\|localhost\|[::1]:<porta>`; `Origin` ausente ou `http://` desses | contra DNS rebinding e páginas no navegador (403) |
| `b64_decode` | base64 com/sem `=` | imagens recebidas |

HTTP: só `POST /mcp` (GET → 405, outro caminho → 404), corpo ≤ 16 MiB (413), resposta `application/json` (sem SSE). Ferramentas do app: `app/frog-devland/src/mcp.rs` (`devland_*`) e `tasks::mcp` (`tasks_*`). ADR 0003.
