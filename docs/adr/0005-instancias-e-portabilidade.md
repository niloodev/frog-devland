# ADR 0005: instâncias isoladas e portabilidade (2026-12-17)

Pedido do usuário: a v1.0.0 deixa de ser feita só para o PC do autor (plano na tarefa #194 da Task Land). Antes de mexer em qualquer coisa, era preciso testar uma cópia de desenvolvimento **ao lado** da instalada, sem fechá-la e sem tocar nos arquivos dela.

## Instâncias
| Antes | Agora |
|---|---|
| Mutex `Local\devland-ilhas`, pastas `%APPDATA%`/`%LOCALAPPDATA%\frog-devland`, Run `FrogDevland`, AUMID `FrogDevland.Ilhas`, MCP `frog-devland` e lar `%USERPROFILE%\swamp` fixos: uma 2ª cópia saía na hora | `--instance <nome>` (1–16 de `a-z0-9-`): tudo deriva de `frog_devland_win::app` (`app_name` = `frog-devland-<nome>`, `mutex_name`, `run_name`, `aumid`, `roaming_dir`, `local_dir`, `swamp_home`). Sem `--instance`, nada muda para quem já usa |

- Instância de teste: atalhos globais desligados (são da padrão), porta MCP 7458 na config nova, nome do MCP registrado nos agentes com o sufixo, lar `%USERPROFILE%\.frog-devland-<nome>\swamp` (nunca o antigo; `[swamp] home` é ignorado), não consulta versão nova e não instala, atualiza nem remove a skill `/tarefas` (as pastas de skills são compartilhadas). Ponte do WSL dela: `frog-mcp-bridge --instance <nome>`.
- `frog-statusline` recebe `--instance` no comando gravado (grava na pasta da instância certa); cada instância só reconhece como "nossa" a própria linha, e a de teste nunca liga nem desliga a status line do Claude Code (o `settings.json` é um só). O `frog-swamp-hook` recebe o caminho do lar, não a instância. O Run da de teste leva `--instance`; o MCP do Wooglet de teste tem o nome da instância.
- Log por Known Folders (antes, `%LOCALAPPDATA%` por variável de ambiente, contra o invariante).
- Lar do Wooglet em instalação nova: `%USERPROFILE%\.frog-devland\swamp`; quem já tem o `%USERPROFILE%\swamp` (com o marcador `.wooglet\lar.json`) continua nele.

## Teste
- `scripts/run-dev.ps1`: compila, copia os 3 exes para `target\devinst\<nome>` (o principal como `frog-devland-<nome>.exe`) e sobe `--instance <nome>`; `-FromMyConfig` copia a config da padrão (só leitura) para testar a migração; `-Stop` encerra só a de teste.
- `scripts/guard.ps1 -Snapshot/-Compare`: hash dos arquivos do usuário (pastas da padrão, lar, skills, `~/.claude.json` só nas chaves `frog-devland*`, `~/.claude/settings.json`, `~/.codex/config.toml`, Run e AUMID) antes e depois; o que a padrão em uso grava sozinha (log, `status.json`, índices, `tasks.json`) fica de fora.
- `scripts/measure-idle.ps1` roda como instância `measure`.

| Risco | Mitigação |
|---|---|
| A de teste registrar o MCP ou a status line por cima da do usuário | nomes e comandos com o sufixo da instância; `guard.ps1` no fim de cada etapa |
| Nome de instância virar caminho estranho | validado (`valid_instance`), recusado antes de qualquer pasta |
