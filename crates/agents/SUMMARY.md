# agents — resumo
O que muda de um agente de terminal para outro (ADR 0007). Sem `unsafe`.

| Item | Forma | Nota |
|---|---|---|
| `Kind::{Claude, Codex}` | `id`, `name`, `instructions_file` (`CLAUDE.md`/`AGENTS.md`), `skills_dir` (`~/.claude/skills`/`~/.agents/skills`), `config_home` | nome próprio, igual em todo idioma |
| `mcp_add_args` / `mcp_remove_args` | puros | Claude: `mcp add --transport http --scope user <nome> <url> [--header Authorization]`; Codex: `mcp add <nome> --url <url>` |
| `register_mcp(kind, exe, home, nome, url, token)` | bloqueia | remove e adiciona pelo CLI do agente; no Codex o token vai em `http_headers` do `config.toml` (só essa chave, backup `config.toml.frog-devland.bak`) |
| `install_skill(kind, home, nome, corpo)` | bloqueia | só com a marca `SKILL_MARK`; a do usuário com o mesmo nome fica (a nossa vai para `SKILL.md.novo`); sem seguir link |
| `session_id_ok`, `resume_args`, `version` | — | retomar: `--resume <id>` (Claude), `resume <id>` (Codex) |
