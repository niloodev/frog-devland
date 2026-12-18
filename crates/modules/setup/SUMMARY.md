# setup — resumo (janela de configuração)
Assistente da 1ª execução e "Revisar configuração" (`docs/DESIGN.md` › Configuração). Janela normal do Windows, não é ilha. Sem `unsafe`.

| Item | Forma | Nota |
|---|---|---|
| `Setup::new(Mode, &Config, dir)` | `-> (Setup, Task<Msg>)` | `Mode::{First, Review}`; detecta o ambiente (`frog-devland-env`) e lê a status line do Claude Code fora da UI |
| `update` / `view` / `wants_close` | contrato de módulo | o app abre a janela (`open_setup`), repassa as mensagens e fecha quando `wants_close` |
| Passos | Idioma (+ aviso de versão), Ambiente, Projetos, Agentes, Ilhas, Resumo, Manutenção (só em Revisar) | nada é gravado antes do "Aplicar" |
| "Aplicar" (`plan::apply`) | uma `edit::Change::Setup(SetupPlan)` + agentes | MCP e `/tarefas` nos agentes marcados (`agents`), status line (`claude::statusline_on`, só se pedida); relatório linha a linha |
| Manutenção (`plan::maintain`) | Reparar, Remover integrações, Exportar diagnóstico | diagnóstico sem perfil nem usuário (`anonymize`), em `%LOCALAPPDATA%\<app>\diagnostico.txt` |
| `layout(ilhas, monitor)` | puro | Dev à direita, Task Land à esquerda, agentes/Swamp na coluna do meio; nunca sobrepõe (testado) |
| `debug_steps` / `debug_step(i)` | capturas | ambiente fictício fixo (cenário `setup` do `visual-check`) |

## Invariantes
- Pular (ou fechar pelo X) na 1ª execução grava só `setup`, para não abrir de novo.
- Agente não encontrado não é marcado; skill de mesmo nome que não é nossa nunca é trocada; a status line de outro programa só é trocada se a pessoa ligar (a anterior fica guardada).
