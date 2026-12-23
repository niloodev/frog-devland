# setup — resumo (janela de configuração)
Assistente da 1ª execução e "Revisar configuração" (`docs/DESIGN.md` › Configuração). Janela normal do Windows, não é ilha. Sem `unsafe`.

| Item | Forma | Nota |
|---|---|---|
| `Setup::new(Mode, &Config, dir)` | `-> (Setup, Task<Msg>)` | `Mode::{First, Review}`; detecta o ambiente (`frog-devland-env`), lê a status line do Claude Code e, em Revisar, o que já está nos agentes (`agents::is_registered`, `skill_is_ours`), tudo fora da UI. Revisar parte do estado real (MCP, skill e status line marcados só onde já são nossos); a 1ª execução marca tudo dos agentes encontrados e liga a Agent Land (o Antigravity sozinho não: sem sessões). "Nada mudou" compara com o rascunho tirado só depois das três leituras |
| `update` / `view` / `wants_close` / `key(enter)` | contrato de módulo | o app abre a janela (`open_setup`), repassa as mensagens e fecha quando `wants_close`; Enter = o primário, Esc = pular / fechar sem gravar (fechar sem gravar volta o idioma) |
| Passos | Idioma (+ versões novas: Desligado / Avisar / Automático), Ambiente, Projetos, Agentes ("Exigir token no MCP" primeiro; um cartão por agente, com "Encontrado" no cabeçalho e o caminho na dica: MCP, `/tarefas`, status line; "Dentro do WSL": a ponte nos agentes da distro; os ausentes num cartão só; `~/.agents/skills` é uma escolha para todos que a dividem), Ilhas, Resumo, Manutenção (só em Revisar) | nada é gravado antes do "Aplicar" |
| "Aplicar" (`plan::apply`) | uma `edit::Change::Setup(SetupPlan)` + agentes | token: ligar gera um (`random_hex`), desligar apaga; MCP e `/tarefas` nos agentes marcados (`agents`), status line (`claude::statusline_on`, só se pedida); relatório linha a linha. Com falha, o primário continua "Aplicar" (tentar de novo); mudar algo depois de aplicar volta a pedir "Aplicar" |
| Manutenção (`plan::maintain`) | Reparar, Remover integrações (segurar 0,9 s), Exportar diagnóstico | Reparar: só onde já há algo nosso. Remover (pelo `agents::{unregister_mcp, remove_skill}`): tira o MCP dos agentes (Copilot, Antigravity e opencode, só onde está registrado; no WSL, a ponte de cada distro guardada em `ponte-wsl.txt` e da config), as skills nossas, o iniciar com o Windows e desliga a nossa status line (volta a anterior); diagnóstico sem perfil nem usuário (`anonymize`), em `%LOCALAPPDATA%\<app>\diagnostico.txt` |
| `refresh_skills()` | bloqueia | início do app e troca de idioma: a `/tarefas` instalada e não editada acompanha |
| `layout(ilhas, monitor)` | puro | Dev à direita, Task Land à esquerda, agentes/Swamp na coluna do meio; nunca sobrepõe (testado) |
| `debug_steps` / `debug_step(i)` | capturas | ambiente fictício fixo (cenário `setup` do `visual-check`) |

## Invariantes
- WSL: os agentes da distro são lidos ao entrar no passo Agentes e só com ela rodando (desligada, sem resposta ou sem agente: a tela diz e oferece "Tentar de novo"). "Aplicar" espera a leitura; o `agents::wsl` confere de novo antes de cada comando. Servidor de outra origem com o nosso nome fica como está.
- Pular (ou fechar pelo X) na 1ª execução grava só `setup`, para não abrir de novo.
- Agente não encontrado não é marcado; skill de mesmo nome que não é nossa nunca é trocada; a status line de outro programa só é trocada se a pessoa ligar (a anterior fica guardada; não encadeia, que precisaria de `cmd /c`).
- Instância de teste: a skill `/tarefas` não é instalada, atualizada nem removida (as pastas de skills são compartilhadas).
