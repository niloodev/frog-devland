# Design — padrões da UI

Quando usar cada peça (Fluent compacto do Windows 11). Medidas e API: `crates/frog-devland-ui/SUMMARY.md`. Toda aba nova segue isto; mudou um padrão, muda aqui e em todas as abas.

## Estrutura de uma aba
| Peça | Padrão | Componente |
|---|---|---|
| Navegação principal | trilho à esquerda (ordem da ilha Dev: `nilo/SUMMARY.md`) | `kit::rail` |
| Sub-abas (navegar entre seções) | seletor no topo, **fora dos cartões**, centrado na altura do 1º cabeçalho; WSL antes de Windows | `kit::selector_bar` |
| Escolher um valor (opção, tema, monitor) | segmentado com moldura — nunca para navegar | `kit::segmented` |
| Conteúdo | cartões: cabeçalho (ícone, título, meta/estado logo depois, ações e pesquisa à direita) + linhas | `kit::panel`, `kit::header` |
| Último cartão | estica até a base do trilho | `kit::panel_ext(…, stretch)` |

## Listas
| Tipo de linha | Altura | Ícone | Uso |
|---|---|---|---|
| 1 linha de texto | `ROW_H_1` | glifo `ICON` na caixa `LIST_LEAD` | portas, pastas, ferramentas |
| 2 linhas / valor + barrinha | `ROW_H_2` | glifo ou ícone de app `ICON_MD` | processos, serviços, containers |
| App (ícone grande) | `ROW_H_3` | ícone de app `ICON_LG` | janelas, bandeja |

- Valores numéricos alinhados à direita em colunas fixas: a coluna ordenada em primário, as demais em secundário. Cor de nível só ≥ 80% (`l.level`).
- Cabeçalho de colunas: legenda terciária; colunas que ordenam são clicáveis, a ativa em texto normal. **Sem setas.**
- Uso por linha: barrinha (`kit::bar`, sem canvas) sob o nome, da coluna ordenada.
- Segunda linha: legenda padrão; terciária só para estado apagado ("minimizada", "Parado").
- Linha clicável: `row_button` (hover sutil; hoje em `nilo/src/views.rs`). Botão direito = menu nativo do Windows (`frog-devland-win::menu`).

## Estados e ações
| Situação | Padrão |
|---|---|
| Carregando | esqueleto na altura das linhas (`kit::skeleton_rows`) |
| Vazio / nada encontrado / erro | `kit::notice` como linha do cartão (erro em `critical`) |
| Estado de algo | bolinha + texto (`kit::status` ou bolinha na caixa à esquerda) |
| Destrutivo (parar, encerrar, limpar) | segurar 0,9 s (`hold::icon` / `framed` / `wide`) |
| Iniciar / abrir | botão de ícone (`kit::icon_button`) com dica |
| Pesquisa | `kit::search_box` à direita do cabeçalho; teclado só enquanto digita (clique liga; Esc, Enter ou clicar fora devolve) |
