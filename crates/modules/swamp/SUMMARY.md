# swamp: Swamp Land (o Wooglet)

A ilha `module = "swamp"` é um chat com um Claude Code headless; quem fala é o Wooglet, um sapo fantoche de pixel que atua atrás de uma vitória-régia (o "Palco"). Sem `unsafe` (FFI em `frog-devland-win`). Referências: tela em `docs/DESIGN.md` (Swamp Land), sapo em `docs/swamp/BIBLIA.md`, processo e prazos no ADR 0004, protocolo em `docs/swamp/SPIKE.md`. Textos da tela em pt-BR e inglês (`t!`, ADR 0006); a persona, o `home/` e as respostas de cartão seguem o mesmo idioma (`for_model`/`m!`).

## Módulos
| Módulo | O que faz |
|---|---|
| `sprite` | Formato de texto dos quadros (`|arte`, `:máscara`, `;fundo`) e o leitor; valida largura, máscara e papéis |
| `mascot` | Máquina de estados pura (ms injetado; contrato na BIBLIA): atividades (um `trabalhando` para todas as ferramentas), histerese e fila de entrada/saída, humores, reações (`emote`, `pet` + `hearts`), ocioso em loop, movimento reduzido. Devolve o quadro e o **próximo prazo** |
| `proto` | Stream-json do `claude -p` (tolerante: `Event::Other`); constrói os pedidos de controle e o `MoodTag` (tira os `[[humor]]` do começo e do meio, mesmo partidos) |
| `chat` | Redutor puro: eventos → itens, tarefas e o `Beat` do sapo; a fila fica na ilha. Segurança do cartão: `dangerous`, `visible`, `safe_rules`, input de MCP à vista; "Sempre permitir" com Desfazer (`allowed`/`undone`); `user_mood` (reação à fala do usuário); histórico com teto (passou de 400, ficam os 300 mais novos, cortado no começo do turno; o Markdown das falas cortadas sai junto) |
| `session` | `Brain` (quem roda por trás: só `Claude` na 1.0; `args`/`remove_env`/`parse`). O processo: `spawn_duplex` num `Job` próprio (a árvore morre no `kill`/`Drop`), sem as variáveis de credencial (lista em ARCHITECTURE › Invariantes), config do app por flag, modo explícito. Threads `devland-swamp-out`/`-in` |
| `home` | `effective_dir(cfg)`: o lar de `[swamp] home` (só dentro do perfil, nunca o próprio perfil; a instância de teste ignora) ou, vazio, `app::swamp_home`. Instala o lar (`CLAUDE.md`, skills, memória; editado vai para `.novo`; pasta alheia recusada) e a config do app (`%LOCALAPPDATA%\<app>\swamp`, fora do cwd e sempre regravada); `transcripts_dir`/`prune_transcripts`: apaga as conversas de dias anteriores que são do lar (efêmeras; o que importa fica no diário) |
| `island` | Estado iced e `update`/`subscription` (abaixo) |
| `selectable` | Falas selecionáveis: `text_editor` só de leitura (sem edição) + "Markdown leve" (`flatten` com `pulldown-cmark`, marcas por linha num `Highlighter`); Ctrl+clique abre o link ou a URL sob o cursor (`url_at`, só `http(s)://`; o Ctrl vem de `tools::ctrl_down`, a ilha não tem o foco) |
| `view`, `scene`, `edges` | A tela, a cena em dois canvas (o sapo, 44 × 30 px em pixel de 3, com os corações em texto `<3`: cache por quadro; o lago até a borda: cache por tema, escala e tamanho; `Fit`: pixel 2 na ilha estreita, sem o céu na ilha baixa) e as bordas do chat que esmaecem (leem a rolagem no redesenho, sem mensagem) |

### `island`
- Falas selecionáveis: `Msg::Select(SelKey, Action)` (só seleção; a fala clicada pede o teclado e `keyboard_lost` solta o foco); a fala do Wooglet sendo escrita é refeita por linha (`stream_wait`) e, ao acabar, inteira na hora (o turno pode seguir), as do usuário por índice só se o texto ainda bate. Sessão sob demanda (`want`), a do dia (`sessao.json`), identificada só pela geração; `claude.exe` achado no `devland-io`. Deltas juntados por lote.
- Relógio `devland-swamp-clock` dorme até o prazo (prazo igual não é reenviado); barra no passo próprio (ADR 0004); oculta, só o prazo do sono (20 min, com o diário antes).
- Fim de turno: sai a fila, o plano "com edições automáticas" volta ao Padrão, a recarga pedida por um Desfazer acontece.
- Comandos de tela nativos (`NATIVE`: `/model`, `/mcp`, `/status`…; `TERMINAL_ONLY` avisam); carinho (`Msg::Pet`); Desfazer (`Msg::UndoRules` → `remove_rules` no `settings.local.json` do lar + `close_session`).
- `close_session` é o único fim da sessão (dormir, Desfazer, Nova conversa, queda, `shutdown` sem janela da ilha): mata o processo, sobe a geração (o que chega de outra é ignorado) e libera a conversa (turno, cartões, modo do plano); a fila e o que ficou sem resposta nenhuma (`unsent`) vão com a próxima fala, ao acordar ou ao reabrir, nunca sozinhos. Cartão sem resposta por 20 min: dorme sem diário e cancela. `wake()` durante o diário cancela o sono; se o diário travar (2 min), a mensagem segue noutra sessão.

## API (contrato de `MODULES.md`)
- `Swamp::{configure(Cfg, visible), update, view, subscription, set_visible, set_look(dark, accent), shutdown, keyboard_wanted, keyboard_lost, debug_steps, debug_step, fixture}` (`debug_step`: 8 conversas sintéticas; `fixture`, feature de mesmo nome: movimento reduzido, lar e Claude "prontos" sem disco); `Cfg { claude, mcp_port, mcp_token, home }` (movimento reduzido: segue o Windows). Escala: o app manda `Msg::Scale` ao abrir a ilha e a cada `Rescaled`. `home::dir()` / `home::transcripts_dir`: o app usa para a Agent Land esconder e não reler as conversas dele.
- `ask(texto)`: a Dev manda `/limpeza-pc` por `nilo::Msg::AskWooglet` (vira mensagem; na fila se ocupado; nunca responde cartão nem apaga o rascunho).

## Arquivos de dados
| Onde | O quê |
|---|---|
| `sprites/wooglet.txt` | O sprite final: o fantoche Palco (gerado por `art/r8/v3/gen.pl` + `examples/px.rs`; ~360 quadros, ~0,7 MB embutido) |
| `art/rN/vK/` | As rodadas de design (ferramenta, fora do runtime). Regerar o sprite: `perl art/r8/v3/gen.pl` (folha `b`; `PADV=a`/`c` geram as outras) (o Perl do Git Bash serve) → `cargo run -p swamp --example px -- <pasta>\wooglet-b.px <pasta>\wooglet-b.txt` → copiar o `wooglet-b.txt` para `sprites/wooglet.txt` (com o comentário da 1ª linha) |
| `home/lar`, `home/app` | O lar (`CLAUDE.md`, skill `diario`, `memoria/`) e a config do app (`settings.json` com hooks, `allow` de leitura do MCP e `deny` da própria config; `persona.md`; `mcp.json`, com `Authorization: Bearer` quando há token). Textos em par `X.md`/`X.en.md`, pelo `Params.lang` (vale na próxima sessão) |
| `tests/fixtures/*.jsonl` | Stream real do spike, sem dados pessoais |

Ferramentas em `examples/`: `px` (pixel → sprite), `preview` (página das rodadas), `island` (mock R4), `probe` (sonda do protocolo sem gastar token; rode a cada versão nova do Claude Code).

## `frog-swamp-hook` (bin, `app/frog-swamp-hook`)
- Ao lado do `frog-devland.exe` (sem ele, settings sem hooks). `session-start <lar>`: `memoria/agora.md` + diário de ontem e hoje (≤ 4 mil por arquivo, 9 mil no total); lar do argumento ou da API, nunca do `cwd`. `pre-compact`: o que preservar. `en` no fim do comando = inglês. Só lê.
