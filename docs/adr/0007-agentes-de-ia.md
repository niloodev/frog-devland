# ADR 0007: vários agentes de IA, token do MCP e ponte do WSL (2026-12-17)

Parte da v1.0.0 (tarefa #194): o app deixa de supor só o Claude Code.

## Agentes
| Antes | Agora |
|---|---|
| `claude.exe` procurado em vários lugares de cada ilha; `claude mcp add` nas Opções; `/tarefas` copiada à mão | crate `agents` (`Kind`, um por agente): nome, arquivo de instruções (`CLAUDE.md` × `AGENTS.md`), pasta de skills (`~/.claude/skills` × `~/.agents/skills`), `mcp add/remove`, retomar sessão (`--resume <id>` × `resume <id>`); `frog-devland-env` acha os exes (PATH, WinGet; conforme o agente, também instalador, npm e o `~/.local/bin` do MSYS2) |

- Skills que o app instala levam uma marca por idioma (`SKILL_MARKS`). A do usuário com o mesmo nome e, desde a v1.3, a nossa que ele editou nunca são sobrescritas: a nova vai para `SKILL.md.novo` (hash do gravado em `skills.json`).
- Codex: o `codex.cmd` do npm precisaria de `cmd /c` (proibido); o app usa o `codex.exe` que o pacote traz.
- Wooglet: só com o Claude Code (o modelo de segurança dele depende de aprovação pelo stdio, `deny` por `--settings` e hooks); o "cérebro" fica atrás de uma interface. O Codex ficou fora da 1.3 (`docs/swamp/SPIKE-CODEX.md`).
- Gemini CLI saiu de cena (jun/2026, virou Antigravity).

### Copilot CLI, Antigravity e opencode (v1.3)
Um `Kind` por agente, e não um adaptador ACP: registrar MCP, skill e retomar são do CLI de cada um. ACP só como fonte de sessões, onde o CLI não basta. Conferido com os binários reais, sem login.

| | Copilot CLI 1.0.129 | Antigravity (`agy`) 1.6.2 | opencode 2.6.5 |
|---|---|---|---|
| MCP | `mcp add`/`remove` | `mcp add`/`remove` | `mcp add --global`; remover = tirar a chave do JSON, com backup |
| Sessões | `sessions list --json` | **fora**: `session/list` do ACP responde "Authentication required" e `conversations list` não tem JSON | `opencode acp` › `session/list` (o `session list` só mostra o projeto atual e deixa um serviço ligado) |
| Retomar | `--resume=<id>` | `--conversation <id>` (sem uso enquanto não há lista) | `--session <id>` |

- `~/.agents/skills` é lida pelos três e pelo Codex: uma cópia só da `/tarefas`; uma escolha vale para todos.
- O VS Code põe no PATH um `copilot.exe` que só chama ou oferece instalar o Copilot CLI (pasta `copilot-shim`): não conta.
- Risco aceito: o Copilot e o opencode rodam sem clique para listar as sessões, pelo exe achado no PATH. Só com o agente já usado, prazo de 20 s e sem atualização automática.
- Remover do opencode não regrava arquivo com comentários: a tela diz o que apagar.
- Os SQLite deles nunca são lidos (formato não documentado). Só no Windows; na distro seguem Claude Code e Codex.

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
