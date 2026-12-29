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
| Carregando | esqueleto na altura das linhas (`kit::skeleton_rows`); linha já conhecida com valor demorado: "Medindo…" no lugar do valor, sem ação |
| Vazio / nada encontrado / erro | `kit::notice` como linha do cartão (erro em `critical`) |
| Estado de algo | bolinha + texto (`kit::status` ou bolinha na caixa à esquerda) |
| Destrutivo (parar, encerrar, limpar) | segurar 0,9 s (`hold::icon` / `framed` / `wide`); o rótulo diz tudo o que será apagado; hover por `kit::hover_veil` |
| Iniciar / abrir | botão de ícone (`kit::icon_button`) com dica, ▷ em secundário (o destaque é de quem já está rodando) |
| Parar | `hold::icon` com `icons::STOP`: quadrado cheio de 10 (o glifo vazado parecia caixa de seleção) |
| Falta algo na config | `kit::notice` com botão que leva à solução ("Abrir config" ou "Opções") |
| Botão com resultado ao lado (registrar agente) | o botão nunca encolhe nem quebra o rótulo; o resultado usa o que sobra e, em ilha estreita, vira ícone (✓ ou alerta) com o texto na dica |
| Versão nova pronta | cartão no topo da Geral (só ali): título "Versão nova pronta" + número em legenda, uma linha dizendo o que acontece sem clicar, "Reiniciar" (destaque) e "Depois" (some até a próxima abertura) com a mesma largura. Reinício que não deu: o mesmo cartão, com o que falhou e "Tentar de novo". Consulta, download e em dia nunca viram cartão |
| Versão (Opções › Geral) | "Versões novas" (Desligado / Avisar / Automático) e "Versão": estado em bolinha + um botão que muda com ele (Procurar, Baixar, Abrir página, Copiar, Reiniciar, Tentar de novo). Abaixo de 480 px, o controle vai para a linha de baixo |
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

## Agent Land
| Peça | Padrão |
|---|---|
| Codex | no cartão "Limites", subcabeçalho "Codex" com as janelas dele; com o Codex presente, as do Claude ganham o subcabeçalho "Claude Code"; sessão de outro agente leva o nome dele na linha ("Codex", "Copilot CLI", "opencode"); a do Claude Code, nenhum |
| Estrutura | cartão "Limites" fixo no topo e, embaixo, o cartão "Sessões", que estica até o fim e é o único que rola (cabeçalho fixo) |
| Limite | a linha de métrica da Dev (Memória): rótulo secundário (76), % em `body` na coluna de valores (96, à direita; cor de nível só ≥ 80%) e `meter` no resto; embaixo, legenda terciária "Janela de 5 h · renova às 15:00"; reset passado = 0% "renovou…". **Nunca número grande** (`subtitle`/hero) |
| Horários | absolutos ("às 15:30", "amanhã às 09:00", "qui às 18:30"), nunca "há X min" (pediria um relógio) |
| Sessões | "Fixadas" (subcabeçalho) no topo e "Recentes" depois (abertas primeiro); alfinete por linha: solto em terciário, fixada cheio no destaque; ▷ retoma; sem título = "Sem título" em secundário e o projeto na 2ª linha; 2ª linha na ordem agente ou WSL, projeto, horário ou estado, modelo (em ilha estreita, corta o modelo) |
| Renomear sessão | lápis terciário antes do alfinete; o título vira campo no lugar (sem moldura, texto selecionado), com o lápis no destaque à esquerda, ✓ e × no lugar das ações e a 2ª linha dizendo as teclas ("Enter salva · Esc cancela · vazio restaura"). Clique fora, fixar ou retomar outra salva antes. Um clique duplo não aciona o botão que aparece no lugar (300 ms). A lista não muda de ordem com o campo aberto |
| Erro de ação | aviso no cartão de onde a ação saiu, título pela origem ("Não deu para retomar a sessão"), detalhe em `critical`; leitura que falhou tem "Tentar de novo" |
| Mudar arquivo de outro programa | aviso com o botão da ação; confirmação inline (aviso + Ligar/Cancelar, mesma largura), nunca modal; "Ligando…/Desligando…" com barra indeterminada |

## Task Land (Fluent, como a Dev)
| Peça | Padrão |
|---|---|
| Topo | emoji + nome do quadro (`subtitle`, ⌄ = menu nativo), pesquisa, filtro (destaque quando ativo), botão de destaque "Nova tarefa"; total em legenda depois do nome; título e colunas na margem 16. Quadro abaixo de 640 (já sem o painel aberto): pesquisa menor, sem total, "Nova tarefa" só com ícone; o nome corta antes das ações |
| Coluna | dividem a largura (`col_width`: 260–480; abaixo de 260 o quadro rola na horizontal) e vão até o fim da altura, cada uma com rolagem própria; fundo `card` + `card_stroke`, raio 8; cabeçalho = bolinha do tom + nome `strong` (corta se longo) + contagem em selo `track` de 16; ações (`+`, `···`) só no hover, em espaço reservado |
| Cartão | escuro: `control_fill`, sem sombra; claro: `raised` + sombra curta só na GPU (na CPU a sombra vazava do recorte; o contorno separa); raio 8; contorno no tom da coluna (45% escuro / 70% claro em repouso, cheio no hover; aberto = destaque); hover = camada `subtle_fill` (`widget::hover`, sem mensagem); sem capa (imagem só no painel); a chave `F-12` em legenda `text_tertiary` no alto, antes do cliente (`F-2 · API`); "Cliente - Tarefa" = cliente em legenda acima e tarefa em `strong` (`split_title`, só exibição); propriedades em legenda: chips de etiqueta, bandeira da prioridade, data (atrasada `critical`, hoje `caution`), checklist (caixa vazia até completar; completo = caixa cheia no destaque), documento se há descrição |
| Concluídas | coluna marcada no menu ("Feito" já vem): título em peso normal e secundário, data e checklist secundários, nunca "atrasada" (nem no filtro e no MCP) |
| Criar | link "+ Nova tarefa" logo depois do último cartão (`kit::link`: sem caixa, texto secundário que vai a primário no hover; alinhado com o texto dos cartões) que vira um cartão com o cursor no título; Enter cria e reabre, Esc fecha sem criar; sair do campo com texto cria (o mesmo em coluna, item e etiqueta). Editando o que já existe (quadro, coluna, título, item), Enter e clicar fora salvam e Esc cancela, como na Agent Land; só a descrição grava no Esc ("Esc conclui"); coluna nova pelo "+" no fim; "Nova tarefa" do topo abre um rascunho que some ao fechar se ficar intocado |
| Arrastar | linha de destaque no alvo, em vãos fixos (nada se move); original com véu; fantasma sólido sem sombra sob o cursor (sombra deixava rastro no tiny-skia) |
| Painel da tarefa | à direita (45% da ilha, 420–720, no máx. 60%), o quadro continua ao lado; divisória de 1 px; cabeçalho fixo na altura do topo do quadro (os fios se alinham): a chave `F-12` em legenda secundária (clique copia, dica "Copiar a chave"; por 1,5 s fica no destaque com ✓ e a dica "Copiada", como o "Copiado" da Dev), status com ⌄ (menu; não repete nas propriedades), "Arquivar" (ícone de caixa com dica; só em tarefa concluída), segurar para excluir (neutro; vermelho só enquanto segura; só ícone com o painel abaixo de 400), ✕; conteúdo rolando: título `TITLE`, propriedades rótulo (136) × valor clicável (hover sutil), "Vazio" terciário, calendário em flyout, checklist com barra, descrição renderizada (clique edita, moldura de destaque) |
| Pesquisa/filtro sem resultado | `kit::notice` "Nada encontrado" com "Limpar" acima das colunas |
| Excluir | tarefa: segurar 0,9 s; coluna/quadro com conteúdo: submenu "Confirmar exclusão" |
| Arquivar | só concluídas: botão no painel ou "Arquivar todas (N)" no menu da coluna de concluídas, sem confirmação (o conteúdo fica num `.md` na pasta; não volta ao quadro); depois, o aviso neutro no pé da ilha ("F-5 arquivada" / "3 tarefas arquivadas", ícone de caixa, link "Abrir arquivadas"; some em 5 s); falha = aviso de erro dizendo que ficaram no quadro; a pasta não aparece no quadro, só "Abrir arquivadas" no menu do quadro (abre no Explorer) |

## Swamp Land (o chat do Wooglet)
O mascote é uma exceção pedida pelo usuário. A marca pessoal dele usa o sapo só como símbolo, mas aqui o Wooglet é o personagem. Desenho e animação: `docs/swamp/BIBLIA.md`. Mock de referência da tela: `crates/modules/swamp/examples/island.html` (R4 v2); o sapo atual é o fantoche das rodadas R6 a R8 (`crates/modules/swamp/art/r8/`).

| Peça | Padrão |
|---|---|
| Estrutura | De cima para baixo: cabeçalho, chat (só ele rola, **ancorado embaixo** e colado no fim), linha fixa de tarefas (se houver), cena do pântano (pixel inteiro, 3 px por padrão) e caixa de texto. O chat esmaece nas bordas (20 px, da cor da ilha para transparente; fora a barra de rolagem) só do lado em que há conversa escondida: em cima, sob o cabeçalho; embaixo, onde encontra o sapo. Com Mica/Acrylic (ilha translúcida), um fio de 1 px `card_stroke` no lugar do gradiente |
| Cabeçalho | Bolinha + "Wooglet" + estado em legenda (o estado some abaixo de 460 px; a bolinha fica). À direita: modelo ("Opus 5.5" ⌄; esforço *ainda não*), modo (⌄; Auto com ícone de raio, Plano no destaque), ⋯ |
| Cena | O Wooglet é um fantoche atrás da vitória-régia rosa (o Palco), numa cena de 44 × 30 px; o lago (traços do wallpaper "Noite no Nilo") segue até a borda da ilha, esmaecendo para a direita (até 20%, para não pesar mais que o sapo). Ilha estreita (a cena não cabe): pixel de 2 em vez de 3. Ilha baixa (menos de 480 DIP): cena compacta, sem o céu vazio do alto, para o chat não sumir. O sapo é clicável (cursor de mão): carinho spammável, cada clique solta mais corações (o texto `<3` em Cascadia Mono negrito, na cor da bochecha, em trilhas que não se encostam; esmaecem no fim da subida, menos no claro); dormindo, o símbolo na água acorda e recebe o carinho. Os pixels caem em pixel físico inteiro (a 125%, 3,75 vira células de 4 px; nunca 3 e 4 alternados) |
| Bolinha de estado | Destaque = trabalhando ou pronto; `caution` = esperando você (aprovação, pergunta, plano, tentando de novo); `critical` = erro; `text_tertiary` = dormindo |
| Falas | Do usuário à direita (escuro: `fill2`; claro: `raised` + `card_stroke_hover`); do Wooglet à esquerda (`card`); raio 8, até 86% da largura, sem ponta. Markdown com código em Cascadia Mono. Texto **selecionável** (arrastar, duplo clique, Ctrl+A, Ctrl+C): `text_editor` só de leitura com "Markdown leve" (negrito, itálico, código em Cascadia Mono, link no destaque, listas com •; tabela e título simplificados), na largura natural da fala, medida uma vez (`Sel::natural`); o endereço de um link aparece entre parênteses depois do texto e **Ctrl+clique** abre no navegador (o clique simples só posiciona a seleção) |
| Linha de ferramenta | Legenda de 12 com ícone de 16: verbo no passado quando acaba ("Buscou…", "Editou… +12 −3", com `tone` verde e vermelho) e no gerúndio enquanto roda ("Rodando…", texto primário; barra indeterminada só na última em andamento, parada depois de 30 s); esperando aprovação: ícone `caution` e "esperando você", sem barra; código de saída ≠ 0 em `critical`; subagente com recuo de 24 |
| Cartões que esperam você | Contorno no destaque. O título é uma pergunta ("Rodar este comando?"); os botões dizem a ação ("Rodar" / "Não rodar"); botões quebram linha na ilha estreita; o Enter com texto na caixa recusa e manda o texto como instrução; Esc recusa. Ferramenta genérica ou de MCP mostra o input resumido (Cascadia Mono, numa segunda caixa). Sem resposta por 20 min, o cartão sai e fica o que ele pedia: a linha da ferramenta em secundário ("Não rodou cargo build: ficou sem resposta", nunca em `critical`), ou um aviso em secundário "Pergunta sem resposta" / "Plano sem resposta" com o texto |
| Comando perigoso | Contorno e legenda em `critical`; "Não rodar" é o primário; "Segure para rodar" é neutro, com 0,9 s de segurar e vermelho só enquanto segura |
| "Sempre permitir" | Link "Sempre permitir neste projeto" com legenda "Libera sem perguntar: <regra>" (só regra segura; nunca em comando perigoso); a dica diz onde ela fica; ⋯ › Abrir as permissões. Depois de gravar, um aviso "Liberado sem perguntar: <regra>" com **Desfazer** (tira do `settings.local.json` do lar e recarrega a sessão, a mesma conversa). Aprovar nos primeiros 300 ms do cartão é ignorado (digitação embalada) |
| Pergunta | Rádio (anel; marcado cheio de destaque com miolo claro) ou caixa no multisseleção, centrados na 1ª linha do rótulo; o número da tecla (1 a 9) à direita; "1 de N" no título; resposta livre pela caixa; "Responder" desabilitado sem escolha nem texto |
| Plano | Recolhido nas 8 primeiras linhas (esmaecido *ainda não*); aberto, rola dentro do cartão acima de 320 px; link "Ver o plano inteiro"; "Aprovar e seguir" / "Aprovar com edições automáticas" / "Pedir ajuste", com uma legenda explicando a diferença |
| Fila | A fala na fila a 60%, com contorno `text_tertiary` (o iced não faz tracejado), a legenda de quando ela vai ("depois desta resposta"; dormindo, "quando ele acordar"; depois de uma queda, "ao reabrir"; nos outros casos, "com a sua próxima mensagem") e "Tirar" (destaque). Um comando `/…` vai num turno só dele. Acordar (botão ou clique no símbolo) e Reabrir mandam a fila; com fila, mexer na caixa não acorda (o aviso e o botão ficam) |
| Avisos | `kit::notice` com ícone: informação (destaque), atenção (`caution`: API cheia; "Tentar agora" *ainda não*), erro (`critical`, com a ação de recuperação: "Reabrir"), dormindo (lua) |
| Caixa de texto | `text_editor` de 1 a 4 linhas, contorno `card_stroke_hover` e linha de baixo (1 px `text_tertiary`; 2 px de destaque com foco); enviar/parar (quadrado cheio) à direita; rodapé com os atalhos do cartão pendente e "US$"; placeholder também conforme o cartão. Clipe e "contexto N%" *ainda não* |
| 1º uso | Fala de boas-vindas e 3 sugestões (botões padrão) que vão para a caixa, sem mandar |
| Comandos de tela | O que no terminal abre uma tela responde na ilha: `/model` e `/permissions` abrem os menus do cabeçalho, `/clear` começa uma conversa nova, `/compact` resume e guarda a memória, `/resume` explica "um dia, uma conversa" (`/model opus` troca direto), `/mcp` um menu com os servidores e o estado, `/status` (`/cost`, `/usage`) um aviso com versão, modelo, modo, MCP e custo, `/memory` a pasta da memória, `/exit` dorme, `/help` explica; os só de terminal (`/agents`, `/hooks`, `/config`…) avisam em vez de calar. Na lista do `/`, os da ilha vêm primeiro |
| `/` e `@` | `/`: lista **flutuante** (flyout: `flyout()`, contorno e sombra levantada; linhas de `ROW_H_1`) logo acima da caixa enquanto digita a 1ª palavra, sem empurrar o sapo; setas marcam (`subtle_fill[1]`), Tab completa, Enter usa o marcado. `@` e anexos *ainda não* |
| Teclado | Esc fecha popup ou menu > recusa o cartão pendente > interrompe; Enter envia (com turno em andamento, põe na fila; com pergunta, responde; com plano e texto, pede ajuste); 1 a 9 escolhem na pergunta (caixa vazia); cartão de ferramenta sem perigo com a caixa vazia: 1 aprova, 2 "sempre" (se houver regra), Esc recusa, e a tecla aparece no botão (decisão do usuário, 2026-12-17); perigoso só segurando; Shift+Enter quebra linha; Shift+Tab alterna o modo |
| Destrutivo no ⋯ | *Ainda não*: "Desfazer N arquivos editados" (segurar 0,9 s, com o rótulo dizendo o que volta) |

## Configuração (assistente de 1ª execução e "Revisar configuração")
Brief do `impeccable shape` (modo Operate), 2026-12-17, sem entrevista (decidido com o plano da v1.0; validar em `docs/VALIDAR.md`). Quem chega: alguém que acabou de baixar o zip, ainda sem saber o que o app faz na máquina dele; quer ver as ilhas funcionando em minutos. Sucesso: ao fechar, as ilhas aparecem certas para o ambiente dele (sem WSL, sem Docker, com Codex…) e nada foi gravado fora do app sem ele ver.

| Peça | Padrão |
|---|---|
| Janela | Janela normal do Windows (com barra de título, na barra de tarefas), **não é ilha**: 720 × 640 DIP (mín. 560 × 480), centrada no monitor principal, fundo sólido do tema, mesmos tokens da Dev. Fecha sozinha ao concluir |
| Estrutura | Cabeçalho fixo (título do passo em `subtitle` + legenda "Passo 2 de 6"), conteúdo em cartões (`kit::panel`) que rola, rodapé fixo: "Pular configuração" à esquerda (link), "Voltar" e o primário ("Próximo" / "Aplicar") à direita |
| Passos | 1 Idioma e boas-vindas (uma frase do que o app faz) + versões novas (Desligado / Avisar / Automático; começa desligado, com uma legenda do que a escolha faz) · 2 Ambiente (WSL e distro, Docker, terminal: tudo já detectado, cada linha com estado e um segmentado `auto`/escolha) · 3 Projetos (pasta no Windows e/ou no WSL; "uma basta") · 4 Agentes de IA (primeiro o cartão "MCP" com "Exigir token no MCP", que vale para todos; um cartão por agente, com "Encontrado" no cabeçalho e o caminho na dica; os ausentes juntos em "Outros agentes"; a `/tarefas` de `~/.agents/skills` liga e desliga junto em todos que a dividem, e a legenda diz quais; caixas "Registrar o MCP", "Instalar a skill /tarefas", e no Claude "Status line"; com WSL, o cartão "Dentro do WSL": um interruptor por agente da distro, "MCP já registrado" no que já tem, e os estados procurando, desligada, não respondeu e nenhum agente, com "Tentar de novo") · 5 Ilhas (caixas por ilha + monitor) · 6 Resumo: lista do que será gravado e onde (config do app; arquivos de cada agente, os da distro, HKCU); falha do "Aplicar" em cima da lista, botão "Aplicar". Com falha, o primário continua "Aplicar" (tentar de novo); mudar algo depois de aplicar volta a pedir "Aplicar" |
| Status line | Não encadeia com a de outro programa (precisaria de `cmd /c`); a de outro só é trocada se a pessoa ligar, e a anterior fica guardada para voltar |
| Detectado | Linha de lista padrão: ícone, nome, legenda com o que achou ("Ubuntu · WSL 2", "não encontrado"); nada some sem explicar |
| Sem nada a escolher | O passo mostra o estado ("Sem WSL nesta máquina") e o "Próximo" já serve; não há passo vazio |
| Revisar | O mesmo fluxo, aberto pelas Opções (e pelo convite após a migração), já preenchido com a config atual, mais um passo final "Manutenção": Reparar integrações, Remover integrações (segurar 0,9 s; tira o MCP dos agentes, as skills nossas, o iniciar com o Windows e desliga a nossa status line, voltando a anterior), Exportar diagnóstico |
| Teclado | Sem campos de texto (pastas pelo seletor do Windows); Enter = primário, Esc = pular / fechar sem gravar (fechar sem gravar volta o idioma) |
| Proibido | Gravar antes do "Aplicar"; ligar o WSL; esconder o que vai mudar fora da pasta do app |
