# agents — resumo
O que muda de um agente de terminal para outro (ADR 0007). Sem `unsafe`.

| Item | Forma | Nota |
|---|---|---|
| `Kind::{Claude, Codex}`, `Kind::ALL` | `id`, `name`, `instructions_file` (`CLAUDE.md`/`AGENTS.md`), `skills_dir` (`~/.claude/skills`/`~/.agents/skills`), `config_home`, `mcp_config_file` | nome próprio, igual em todo idioma |
| `mcp_add_args` / `mcp_remove_args` / `mcp_name_ok` | puros | Claude: `mcp add --transport http --scope user <nome> <url> [--header Authorization]`; Codex: `mcp add <nome> --url <url>`; nome `[a-z0-9-]`, 1–40 |
| `register_mcp(kind, exe, home, nome, url, token)` | bloqueia | só `http://127.0.0.1:` e nome válido; remove e adiciona pelo CLI do agente (teto de 60 s cada); antes, cópia única do arquivo do agente em `%LOCALAPPDATA%\<app>\backup\<agente>-<arquivo>` |
| `with_codex_header(texto, nome, token)` | puro | no Codex o token vai em `[mcp_servers.<nome>].http_headers` do `config.toml` (só essa chave; tmp + rename) |
| `install_skill(kind, home, nome, corpo)` | bloqueia | só com a marca `SKILL_MARK`; a do usuário com o mesmo nome fica (a nossa vai para `SKILL.md.novo`); sem seguir link |
| `session_id_ok`, `resume_args`, `version`, `local_abs` | — | retomar: `--resume <id>` (Claude), `resume <id>` (Codex) |

## Invariantes
- Único lugar que grava MCP e skills fora da pasta do app, sempre por escolha da pessoa (assistente ou "Registrar" nas Opções): `SKILL.md` com a marca, `http_headers` do `config.toml` do Codex (com backup) e o que o `mcp add` do CLI do agente grava. Fora daqui só a status line (crate `claude`, com confirmação) e o "Remover integrações" do assistente (apaga só a skill com a marca).
