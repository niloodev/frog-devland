# ADR 0007: vários agentes de IA, token do MCP e ponte do WSL (2026-12-17)

Parte da v1.0.0 (tarefa #194): o app deixa de supor só o Claude Code.

## Agentes
| Antes | Agora |
|---|---|
| `claude.exe` procurado em vários lugares de cada ilha; `claude mcp add` nas Opções; `/tarefas` copiada à mão | crate `agents` (`Kind::{Claude, Codex}`): nome, arquivo de instruções (`CLAUDE.md` × `AGENTS.md`), pasta de skills (`~/.claude/skills` × `~/.agents/skills`), `mcp add/remove`, retomar sessão (`--resume <id>` × `resume <id>`); `frog-devland-env` acha os dois exes (PATH, instalador nativo, WinGet, npm e o `~/.local/bin` do MSYS2) |

- Skills que o app instala levam uma marca por idioma (`SKILL_MARKS`). A do usuário com o mesmo nome e, desde a v1.3, a nossa que ele editou nunca são sobrescritas: a nova vai para `SKILL.md.novo` (hash do gravado em `skills.json`).
- Codex: o `codex.cmd` do npm precisaria de `cmd /c` (proibido); o app usa o `codex.exe` que o pacote traz.
- Wooglet: na v1.0 só com o Claude Code (o modelo de segurança dele depende de aprovação pelo stdio, `deny` por `--settings` e hooks); o "cérebro" fica atrás de uma interface para o Codex entrar na 1.1.
- Gemini CLI saiu de cena (jun/2026, virou Antigravity); Copilot, `agy` e opencode entram depois, de preferência por um adaptador ACP.

## Token do MCP
| Risco | Mitigação |
|---|---|
| Programa local qualquer (até de outra conta do Windows) lendo o sistema e editando a Task Land | instalação nova nasce com `[mcp] token` (aleatório); o servidor exige `Authorization: Bearer <token>` (comparação em tempo constante). O registro nos agentes já manda o cabeçalho (Claude: `--header`; Codex: `http_headers` no `config.toml`, só essa chave, com backup) |
| Quem já usa perder o acesso | a config migrada continua sem token (ADR 0003: pedido do usuário); liga e desliga no assistente ("Exigir token no MCP", em Revisar configuração), não nas Opções |
| O Wooglet ficar de fora | o `mcp.json` do lar leva o `Authorization: Bearer` quando há token |

## Ponte do WSL
Um agente dentro do WSL só alcança o `127.0.0.1` do Windows com a rede `mirrored`, que mexe no `.wslconfig`. Em vez disso, `frog-mcp-bridge.exe` (ao lado do app) é registrado como servidor MCP **stdio** no agente do WSL, rodando pelo interop (`/mnt/c/...`): lê cada mensagem JSON-RPC do stdin e repassa ao servidor do Windows (com o token da config da instância). O servidor continua só em loopback.

- Até a v1.2 a ponte era registrada à mão; o comando ainda vale: `claude mcp add frog-devland -- /mnt/c/<pasta do app>/frog-mcp-bridge.exe` (instância de teste: `... frog-mcp-bridge.exe --instance <nome>`).
- WSL (v1.3): a Agent Land lê os rollouts do Codex da distro, e o assistente registra a ponte nos agentes de lá (só com a distro rodando). Antes, a ponte é aberta lá dentro (caminho pelo `wslpath`) e o arquivo é copiado; se o `mcp add` falhar, o registro anterior volta. Um servidor de outra origem com o mesmo nome nunca é trocado nem removido. A ponte já registrada segue o app noutra pasta (com a Agent Land ligada; senão, "Reparar").
- Shell: `bash -lc` com as pastas de sempre (inclusive a do nvm). O interativo (`-lic`) só se nada foi achado ou se o `.bashrc` muda `CODEX_HOME`/`CLAUDE_CONFIG_DIR`: ele pode levar dezenas de segundos.

## Status line do Claude Code
- Não encadeia com a de outro programa: rodar as duas precisaria de `cmd /c` (proibido).
- O assistente troca a de outro programa só se a pessoa ligar; a anterior fica guardada e volta ao desligar (Agent Land › Desligar ou "Remover integrações").
