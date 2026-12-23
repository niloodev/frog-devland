# agents — resumo
O que muda de um agente de terminal para outro (ADR 0007). Sem `unsafe`.

| Item | Forma | Nota |
|---|---|---|
| `Kind::{Claude, Codex, Copilot, Antigravity, Opencode}` | `ALL`, `COUNT`; `id`, `name`, `exe(&Env)`, `detect()`, `skills_dir`, `config_home`, `mcp_config_file` | listas por `Kind as usize`; `Kind::WSL` = os atendidos na distro (os dois primeiros); `Kind::SKILL_DIRS` = um por pasta (`~/.claude/skills`; `~/.agents/skills`, dividida pelos outros quatro) |
| `codex_home(home)` | lê o ambiente | `CODEX_HOME` só se for caminho local (`frog_devland_env::local_path`), senão `~/.codex`; a única leitura dele no app (o `COPILOT_HOME` segue a mesma regra) |
| `mcp_add_args` / `mcp_remove_args` / `mcp_name_ok` | puros | Claude: `mcp add --transport http --scope user <nome> <url> [--header Authorization]`; Codex: `mcp add <nome> --url <url>`; Copilot e Antigravity: opções antes do nome; opencode: `--global`, cabeçalho com `=`, sem `mcp remove`; nome `[a-z0-9-]`, 1–40 |
| `register_mcp(kind, exe, home, nome, url, token)` / `unregister_mcp(kind, exe, home, nome)` | bloqueiam | só `http://127.0.0.1:` e nome válido; pelo CLI do agente (teto de 60 s cada); antes, cópia única do arquivo do agente em `%LOCALAPPDATA%\<app>\backup\<agente>-<arquivo>` |
| `is_registered(kind, home, nome)` / `registered_in(kind, texto, nome)` | bloqueia / puro | lê o arquivo do `mcp add` sem rodar o CLI (heurística: `"<nome>"` no JSON, `[mcp_servers.<nome>]` no TOML) |
| `unregister_mcp` no opencode | bloqueia; dispensa o exe | edita `opencode.json`/`opencode.jsonc` (só `mcp.servers.<nome>`, com backup, sem seguir link); arquivo com comentários não é regravado: o erro diz o que apagar |
| `with_codex_header(texto, nome, token)` | puro | no Codex o token vai em `[mcp_servers.<nome>].http_headers` do `config.toml` (só essa chave; tmp + rename; recusa link) |
| `wsl::probe(&Distro)` → `Probe{exe, …}` | bloqueia; `Distro{wsl, name, home, running}`: `running` é conferido antes de cada comando e acesso | um bash só: agentes (os do Windows não contam), arquivos de config (`CLAUDE_CONFIG_DIR`, `CODEX_HOME` de lá) e a ponte pelo `wslpath`; `bash -lc` nas pastas de sempre (nvm incluso), `-lic` só na falta |
| `wsl::{entry, register, unregister}` `(&Distro, &Probe, kind, nome)`, `follow_app(&Distro, nome)` | bloqueiam; `Entry::{Missing, Bridge(cmd), Other}` | a ponte `BRIDGE` no `mcp add` de lá (stdio, sem token no arquivo); `register` testa a ponte, copia o arquivo (`<agente>-wsl-<distro>-<arquivo>`) e desfaz se falhar; `Other` nunca muda |
| `wsl::resume_script(kind, id)` | puro | o `bash -lc` do "Retomar", sem `;` nem aspas duplas (o WT recusa) |
| `install_skill`, `refresh_skill`, `put_skill` | bloqueiam, uma por vez (trava); `known` = `text_hash` dos textos nossos (publicados e atuais) | hash do gravado em `%LOCALAPPDATA%\<app>\skills.json`; editada pela pessoa ou dela fica (a nossa vai para `SKILL.md.novo`); `refresh` só troca a que ninguém editou e não cria nada; sem seguir link |
| `remove_skill(kind, home, nome, known)` / `skill_is_ours(kind, home, nome)` | bloqueiam | só com uma das `SKILL_MARKS` (uma por idioma); a nossa editada vira `SKILL.md.bak` (`.bak2`… se já houver); a pasta sai se vazia |
| `session_id_ok`, `session_id_of(kind, id)`, `session_id_any(id)`, `resume_args` | puros | retomar: `--resume <id>` (Claude), `resume <id>` (Codex), `--resume=<id>` (Copilot), `--conversation <id>` (Antigravity), `--session <id>` (opencode); id 8–64 de hex e `-`, no opencode `ses_` + letras e números |

## Invariantes
- Único lugar que mexe em MCP e skills fora da pasta do app, sempre por escolha da pessoa (assistente ou "Registrar" nas Opções; a ponte já registrada e a skill não editada seguem o app sozinhas): `SKILL.md` com a marca, `http_headers` do `config.toml` do Codex e `mcp.servers.<nome>` do opencode (com backup) e o que o `mcp add`/`mcp remove` do CLI do agente grava. Fora daqui só a status line (crate `claude`, com confirmação).
