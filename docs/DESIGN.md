# Design — padrões da UI

Quando usar cada peça (Fluent compacto do Windows 11). Medidas e API: `crates/frog-devland-ui/SUMMARY.md`. Toda aba nova segue isto; mudou um padrão, muda aqui e em todas as abas.

## Estrutura de uma aba
| Peça | Padrão | Componente |
|---|---|---|
| Navegação principal | trilho à esquerda (ordem da ilha Dev: `nilo/SUMMARY.md`) | `kit::rail` |
| Sub-abas (navegar entre seções) | seletor no topo, **fora dos cartões**, centrado na altura do 1º cabeçalho; WSL antes de Windows | `kit::selector_bar` |
| Escolher um valor (opção, tema, monitor) | segmentado com moldura — nunca para navegar | `kit::segmented` |
| Conteúdo | cartões: cabeçalho (ícone, título, meta/estado logo depois, ações e pesquisa à direita) + linhas | `kit::panel`, `kit::header` |
| Último cartão | estica até o fim da ilha (no mínimo, a base do trilho) | `kit::panel_ext(…, stretch)` |

## Listas
| Tipo de linha | Altura | Ícone | Uso |
|---|---|---|---|
| 1 linha de texto | `ROW_H_1` | glifo `ICON` na caixa `LIST_LEAD` | portas, pastas, ferramentas |
| 2 linhas / valor + barrinha | `ROW_H_2` | glifo ou ícone de app `ICON_MD` | processos, serviços, containers |
| App (ícone grande) | `ROW_H_3` | ícone de app `ICON_LG` | janelas, bandeja |

- Valores numéricos alinhados à direita em colunas fixas: a coluna ordenada em primário, as demais em secundário. Cor de nível só ≥ 80% (`l.level`): na barra, ou no valor quando há gráfico (CPU, GPU).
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
| Destrutivo (parar, encerrar, limpar) | segurar 0,9 s (`hold::icon` / `framed` / `wide`); o rótulo diz tudo o que será apagado; hover por `kit::hover_veil` |
| Iniciar / abrir | botão de ícone (`kit::icon_button`) com dica, ▷ em secundário (o destaque é de quem já está rodando) |
| Parar | `hold::icon` com `icons::STOP`: quadrado cheio de 10 (o glifo vazado parecia caixa de seleção) |
| Falta algo na config | `kit::notice` com botão que leva à solução ("Abrir config" ou "Opções") |
| Selo no trilho | só bolinha (`Badge::Dot`); a contagem fica no cabeçalho da aba |
| Ordem (serviços, projetos do Docker) | ativo primeiro, depois A–Z; containers avulsos por último |
| Botão principal | diz a ação ("Abrir terminal"), não o nome do alvo |
| Pesquisa | `kit::search_box` à direita do cabeçalho; teclado só enquanto digita (clique liga; Esc, Enter ou clicar fora devolve) |

## Grade (arrastar bordas e Win+Shift+G)
| Peça | Padrão |
|---|---|
| Durante o arrasto | ilhas paradas; véu translúcido, células discretas, destino no destaque (34% + contorno 3) com nome e tamanho ("5 × 4"); vizinhas já na área nova, em superfície neutra |
| Conflito ao mover | destino em `critical` e "Já tem uma ilha aqui" ("Ocupado" em ilha estreita); soltar não muda nada |
| Modo layout | barra embaixo (dica, Cancelar, Salvar) que some durante o arrasto |

## Cor
| Uso | Token |
|---|---|
| Estado ativo (ligado, rodando, aberto, copiado, concluído), gráficos, seleção | destaque do Windows (`l.accent`) — **nunca verde fixo**: com destaque vermelho, tudo fica vermelho |
| Atenção / erro | `l.caution()` / `l.critical()` (só para isso) |
| Conteúdo do usuário com cor própria (bolinha da coluna, etiquetas, prioridade da Task Land) | tons do Notion (`l.tone*`); não são estado do sistema |

## Claude Land
| Peça | Padrão |
|---|---|
| Estrutura | cartão "Limites" fixo no topo; `selector_bar` Uso \| Sessões; o cartão da sub-aba estica até o fim e só ele rola (cabeçalho fixo) |
| Limite | a linha de métrica da Dev (Memória): rótulo secundário (76), % em `body` na coluna de valores (96, à direita; cor de nível só ≥ 80%) e `meter` no resto; embaixo, legenda terciária "Janela de 5 h · renova às 15:00"; reset passado = 0% "renovou…". **Nunca número grande** (`subtitle`/hero) |
| Horários | absolutos ("às 15:30", "amanhã às 09:00", "qui às 18:30"), nunca "há X min" (pediria um relógio) |
| Gráfico de dias | colunas sem canvas (vão `SPACE_XS`), hoje no destaque cheio e os outros a 50% (65% no claro, senão somem no cartão branco); dia vazio = traço no tom do trilho; dica com o dia e o total; eixo só com o 1º dia e "hoje" |
| Sessões | "Fixadas" (subcabeçalho) no topo e "Recentes" depois (abertas primeiro); alfinete por linha: solto em terciário, fixada cheio no destaque; ▷ retoma; sem título = "Sem título" em secundário e o projeto na 2ª linha |
| Erro de ação | aviso no cartão de onde a ação saiu, título pela origem ("Não deu para retomar a sessão"), detalhe em `critical`; leitura que falhou tem "Tentar de novo" |
| Mudar arquivo de outro programa | aviso com o botão da ação; confirmação inline (aviso + Ligar/Cancelar, mesma largura), nunca modal; "Ligando…/Desligando…" com barra indeterminada |

## Task Land (Fluent, como a Dev)
| Peça | Padrão |
|---|---|
| Topo | emoji + nome do quadro (`subtitle`, ⌄ = menu nativo), pesquisa, filtro (destaque quando ativo), botão de destaque "Nova tarefa"; total em legenda depois do nome; título e colunas na margem 16. Quadro abaixo de 640 (já sem o painel aberto): pesquisa menor, sem total, "Nova tarefa" só com ícone; o nome corta antes das ações |
| Coluna | dividem a largura (`col_width`: 260–480; abaixo de 260 o quadro rola na horizontal) e vão até o fim da altura, cada uma com rolagem própria; fundo `card` + `card_stroke`, raio 8; cabeçalho = bolinha do tom + nome `strong` (corta se longo) + contagem em selo `track` de 16; ações (`+`, `···`) só no hover, em espaço reservado |
| Cartão | escuro: `control_fill`, sem sombra; claro: `raised` + sombra curta só na GPU (na CPU a sombra vazava do recorte; o contorno separa); raio 8; contorno no tom da coluna (45% escuro / 70% claro em repouso, cheio no hover; aberto = destaque); hover = camada `subtle_fill` (`widget::hover`, sem mensagem); sem capa (imagem só no painel); "Cliente - Tarefa" = cliente em legenda acima e tarefa em `strong` (`split_title`, só exibição); propriedades em legenda: chips de etiqueta, bandeira da prioridade, data (atrasada `critical`, hoje `caution`), checklist (caixa vazia até completar; completo = caixa cheia no destaque), documento se há descrição |
| Concluídas | coluna marcada no menu ("Feito" já vem): título em peso normal e secundário, data e checklist secundários, nunca "atrasada" (nem no filtro e no MCP) |
| Criar | link "+ Nova tarefa" logo depois do último cartão (`kit::link`: sem caixa, texto secundário que vai a primário no hover; alinhado com o texto dos cartões) que vira um cartão com o cursor no título; Enter cria e reabre, Esc fecha sem criar; sair do campo com texto cria (o mesmo em coluna, item e etiqueta); coluna nova pelo "+" no fim; "Nova tarefa" do topo abre um rascunho que some ao fechar se ficar intocado |
| Arrastar | linha de destaque no alvo, em vãos fixos (nada se move); original com véu; fantasma sólido sem sombra sob o cursor (sombra deixava rastro no tiny-skia) |
| Painel da tarefa | à direita (45% da ilha, 420–720, no máx. 60%), o quadro continua ao lado; divisória de 1 px; cabeçalho fixo na altura do topo do quadro (os fios se alinham): status com ⌄ (menu; não repete nas propriedades), segurar para excluir (neutro; vermelho só enquanto segura; só ícone com o painel abaixo de 400), ✕; conteúdo rolando: título `TITLE`, propriedades rótulo (136) × valor clicável (hover sutil), "Vazio" terciário, calendário em flyout, checklist com barra, descrição renderizada (clique edita, moldura de destaque) |
| Pesquisa/filtro sem resultado | `kit::notice` "Nada encontrado" com "Limpar" acima das colunas |
| Excluir | tarefa: segurar 0,9 s; coluna/quadro com conteúdo: submenu "Confirmar exclusão" |
