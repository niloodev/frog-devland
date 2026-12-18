# agents — resumo
O que muda de um agente de terminal para outro (ADR 0007). Sem `unsafe`.

| Item | Forma | Nota |
|---|---|---|
| `Kind::{Claude, Codex}`, `Kind::ALL` | `id`, `name`, `skills_dir` (`~/.claude/skills`/`~/.agents/skills`), `config_home`, `mcp_config_file` | nome próprio, igual em todo idioma |
| `codex_home(home)` | lê o ambiente | `CODEX_HOME` só se for caminho local (`frog_devland_env::local_path`), senão `~/.codex`; a única leitura dele no app |
| `mcp_add_args` / `mcp_remove_args` / `mcp_name_ok` | puros | Claude: `mcp add --transport http --scope user <nome> <url> [--header Authorization]`; Codex: `mcp add <nome> --url <url>`; nome `[a-z0-9-]`, 1–40 |
| `register_mcp(kind, exe, home, nome, url, token)` / `unregister_mcp(kind, exe, home, nome)` | bloqueiam | só `http://127.0.0.1:` e nome válido; pelo CLI do agente (teto de 60 s cada); antes, cópia única do arquivo do agente em `%LOCALAPPDATA%\<app>\backup\<agente>-<arquivo>` |
| `is_registered(kind, home, nome)` / `registered_in(kind, texto, nome)` | bloqueia / puro | lê o arquivo do `mcp add` sem rodar o CLI (heurística: `"<nome>"` no JSON, `[mcp_servers.<nome>]` no TOML) |
| `with_codex_header(texto, nome, token)` | puro | no Codex o token vai em `[mcp_servers.<nome>].http_headers` do `config.toml` (só essa chave; tmp + rename; recusa link) |
| `install_skill` / `remove_skill` / `skill_is_ours` `(kind, home, nome)` | bloqueiam | só com a marca `SKILL_MARK`; a do usuário com o mesmo nome fica (a nossa vai para `SKILL.md.novo`); remover apaga só arquivo com a marca e a pasta se vazia; sem seguir link |
| `session_id_ok`, `resume_args` | puros | retomar: `--resume <id>` (Claude), `resume <id>` (Codex); id 8–64 de hex e `-` |

## Invariantes
- Único lugar que mexe em MCP e skills fora da pasta do app, sempre por escolha da pessoa (assistente ou "Registrar" nas Opções): `SKILL.md` com a marca, `http_headers` do `config.toml` do Codex (com backup) e o que o `mcp add`/`mcp remove` do CLI do agente grava. Fora daqui só a status line (crate `claude`, com confirmação).
