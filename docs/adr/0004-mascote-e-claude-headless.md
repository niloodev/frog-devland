# ADR 0004: Wooglet, o mascote animado, e o Claude Code headless (2026-12-17)

Pedido do usuário: a Swamp Land (I10), com um sapinho de pixel (começou como ASCII; ver BIBLIA), o **Wooglet**, que é a cara de um assistente Claude Code de uso diário, num chat próprio.

## Animação por prazo
| Antes | Agora |
|---|---|
| Só o tick de 1 s da Dev era exceção à regra "sem polling" (ADR 0002). As animações da UI usam `window::frames()` enquanto algo anima | O Wooglet agenda **um prazo por vez**: o próximo quadro ou a próxima piscada sorteada. Não existe laço: em ocioso, o único timer é o da próxima piscada (intervalos e decaimento: `docs/swamp/BIBLIA.md`) |

- **Ilha oculta ou pausada** (coberta, tela apagada, sessão bloqueada): o sapo e a barra param. Só fica o prazo do sono (20 min), para o `claude` não ficar vivo sem limite. Ao voltar, o sapo vai direto para a pose do estado atual.
- **Decaimento**: loops (pensando, aprovação, ferramenta) param numa pose depois de 60 s; dormindo, depois de 10 min; o erro segura o último quadro. Nenhum estado anima para sempre.
- **Movimento reduzido** (`SPI_GETCLIENTAREAANIMATION` do Windows, relido a cada config):
  - poses paradas, com troca seca;
  - nenhum timer de animação;
  - o estado também em texto.
- **Custo**: até ~6 quadros por segundo do sapo em estado ativo, e a barra da ação em andamento a 4/s só nos primeiros 30 s dela (esperando aprovação, parada).
- **Atualização (2026-12-18, #212, o fantoche)**: o prazo é o próximo quadro, o fim da histerese (400 ms) ou o passo de um coração do carinho (180 ms, só enquanto há corações). O ocioso é um loop que respira por 2 min depois do último sinal de vida (~75 acordadas por minuto) e então fica parado, acordando só para as raras e o sonolento; sem piscada sorteada; o erro respira e decai em 60 s como os outros loops; o "falando" chega a ~16 quadros por segundo em rajada (média ~7).

## Claude Code headless
- **Processo**: `claude -p --input-format stream-json --output-format stream-json --verbose --include-partial-messages --permission-prompt-tool stdio --permission-mode <modo> --settings <app>\settings.json --append-system-prompt-file <app>\persona.md [--mcp-config <app>\mcp.json]`, com cwd = `%USERPROFILE%\swamp` (o lar do Wooglet).
- **Ciclo de vida**:
  - sobe sob demanda, na 1ª mensagem;
  - um dia, uma sessão; as conversas são efêmeras: a conversa nova apaga os transcripts dos dias anteriores (`~\.claude\projects\<lar>`, conferindo o `cwd`; a `memory/` fica);
  - no mesmo dia, volta com `--resume`;
  - 20 min sem conversa: guarda no diário o que importa (`/diario`, com ≥ 3 turnos; triagem, não registro de tudo; até 2 min) e encerra; escrever ou clicar na caixa durante o diário cancela o sono;
  - mensagem com turno em andamento fica na fila **da ilha** (não no stdin), para o "Tirar" funcionar; sai junta no fim do turno (um comando `/…` vai sozinho, num turno dele); se a sessão fechar antes, volta para a fila o que não teve resposta nenhuma;
  - a conversa guardada não existe mais (`resume_target_not_found`): começa outra e reenvia o que esperava.
- **Autenticação**: usa o login da assinatura. As variáveis de credencial e de aninhamento (lista em ARCHITECTURE › Invariantes) saem do ambiente do filho para o CLI não cobrar pela API. Validado no spike: `docs/swamp/SPIKE.md`.
- **Aprovação de ferramenta**:
  - o pedido chega pelo stdio (`can_use_tool`) e vira uma pergunta do Wooglet na ilha;
  - nada é aprovado sozinho;
  - sem resposta, a ferramenta espera até 20 min; aí ele dorme, sem diário, e o pedido é cancelado.
- **Interromper**: `control_request interrupt`, sem matar o processo.

| Risco | Mitigação |
|---|---|
| O sapo agir fora do pedido | Toda ferramenta que muda algo passa pela aprovação na UI. O lar tem as regras do usuário (CLAUDE.md) |
| O CLI cobrar pela API em vez da assinatura | Variáveis de credencial removidas do ambiente do filho |
| Hooks e MCP rodam no `-p` sem diálogo de confiança: uma injeção de prompt editando `.claude/settings.json` no cwd ganharia execução | A config do app (`settings.json`, `mcp.json`, persona) mora em `%LOCALAPPDATA%\frog-devland\swamp`, fora do cwd, entra por `--settings`/`--mcp-config`, é sempre regravada e tem `deny` para editar `.claude/`, `.mcp.json`, `CLAUDE.md` e a pasta do app. No lar só ficam `CLAUDE.md`, skills e memória |
| "Sempre permitir" liberar demais (`setMode`, `Bash(git push:*)`) | Só `addRules` em `localSettings`/`session`, nunca para comando perigoso; o botão mostra a regra; com Desfazer (tira a regra do `settings.local.json` do lar e recarrega a sessão) |
| Aprovar às cegas (MCP, conectores) | O cartão mostra o input resumido; invisíveis e bidi aparecem escapados e viram perigo |
| Memória perdida ao compactar | `SessionStart(compact)` reinjeta `memoria/agora.md` e o diário. `PreCompact` diz o que preservar |
| Apagar o que não é do Wooglet | Só a pasta do lar em `projects`, só `*.jsonl` com `cwd` no lar e as pastas de sessão deles, de dias anteriores, sem seguir link; `memory/` fica |
| Processo filho órfão | Job object próprio com `KILL_ON_JOB_CLOSE`: "Nova conversa", dormir e o app caindo encerram a árvore inteira (comandos longos, servidores MCP) |

**Lar e hooks**: `home/` vai embutido no exe (qualquer PC com o Claude Code logado); os hooks de memória são o `frog-swamp-hook.exe` ao lado do app (sem ele, settings sem hooks). Persona por `--append-system-prompt-file`, para manter as ferramentas do Claude Code.
