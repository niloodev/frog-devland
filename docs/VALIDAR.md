# Validação visual (acumulada)

## 1.4.0: o chat do Wooglet depois do sono (2026-12-29)
Conferido por teste, também com o Claude Code de verdade (prazo do sono adiantado): cartão esperando, volta com o diário travado, queda no meio da resposta e acordar continuando a conversa. Com o app instalado (o usuário validou os marcados em 2026-12-29; os outros pedem 20 min de espera):
- [ ] **Cartão esperando**: pedir algo que precise de aprovação, sair por mais de 20 min e voltar: ele dormiu, a conversa mostra o que ficou sem resposta (comando, pergunta ou plano) e uma mensagem nova acorda e é respondida.
- [ ] **Fila com ele dormindo**: a mensagem que esperava diz "vai quando ele acordar"; "Acordar" manda ela na hora. Clicar na caixa não esconde o botão.
- [x] **Escrever no lugar de aprovar**: o texto vai uma vez só, sem "Na fila".
- [x] **Compactar ou guardar no diário no meio de uma resposta**: vai uma vez só, depois que ela termina.
- [ ] **PC suspenso**: conversar 3 vezes ou mais, suspender o PC por mais de 20 min, voltar e escrever logo: a resposta chega inteira e ele segue acordado (com o diário travado, em até 2 min).
- [x] **Monitor desligado ou desconectado** com a Swamp Land nele: ao voltar, o chat responde e continua a conversa.

## 1.4.0: renomear sessões na Agent Land (2026-12-29)
Conferido por teste, por captura e com o `--name` do Claude Code de verdade; no WSL, com um comando de teste no lugar do agente. Validado pelo usuário com o app instalado (2026-12-29):
- [x] **Renomear**: lápis, escrever, Enter; Esc cancela; clique fora guarda; vazio volta ao título original. Reiniciar o app: o nome continua.
- [x] **Clique fora**: numa área vazia da própria ilha, em outra ilha e em outro programa; os três salvam.
- [x] **Com o chat do Wooglet focado**, clicar no lápis: o que você digita vai para o nome. E o contrário: com o nome aberto, clicar no chat ou na pesquisa da Dev.
- [x] **Clique duplo** no lápis, no ✓ e no ×: nada abre nem é fixado sem querer.
- [x] **Retomar com nome novo**, no Windows e no WSL: o Claude Code mostra o nome (e na lista do `/resume`).
- [x] **`/rename` no terminal** depois de renomear na ilha: a ilha passa a mostrar o do terminal.
- [x] **Ilha estreita**: lápis, alfinete e ▷ cabem, o título corta sem invadir os botões e o horário aparece inteiro (vem antes do modelo).
- [x] **Task Land, Esc**: editando o nome do quadro ou da coluna, o título ou um item, Esc volta ao que era; Enter e clicar fora salvam. Na descrição, Esc conclui e grava.

## 1.3.0: atualização pelo app (2026-12-22)
Conferido por teste com exes de verdade (`scripts/test-update.ps1`) e por captura (cenário `update`). A primeira troca real, da 1.3.0 para a 1.4.0, funcionou em 2026-12-29. Com o app instalado:
- [ ] **Escolher**: em Opções › Geral, "Versões novas" em Automático; "Versão" mostra "em dia".
- [ ] **Aviso**: com uma versão nova, o cartão aparece no topo da Geral e chega um toast; "Depois" esconde até a próxima abertura e "Reiniciar" continua em Opções.
- [x] **Reiniciar**: o app fecha e volta em segundos na versão nova, com as tarefas, a config e a status line como estavam.
- [ ] **Assistente**: no 1º passo, o seletor de versões novas e a legenda de cada escolha.

## 1.3.0: Wooglet, WSL e ferramentas (2026-12-22)
- [ ] **Ctrl+clique**: nas falas do Wooglet, Ctrl+clique num link (no texto ou no endereço) abre o navegador; sem Ctrl, só seleciona; no vazio da linha, nada.
- [ ] **Agente no WSL**: com a distro rodando, Opções › Revisar configuração › Agentes de IA › "Dentro do WSL": ligar um agente, aplicar e, de dentro do WSL, chamar `tasks_list_boards`. Quem já tem um servidor `frog-devland` próprio vê o aviso, e ele fica como está. Com a distro desligada, a tela diz e nada a liga.
- [ ] **Retomar no WSL**: uma sessão do Claude Code abre rápido, na pasta certa. Com o Codex instalado na distro, as dele aparecem com "Codex · WSL" e também retomam.
- [ ] **Inglês**: com o app em inglês, uma conversa nova do Wooglet responde em inglês e mantém o humor; de volta ao português, tudo como antes. `/tarefas` num agente e `/limpeza-pc` pela Dev seguem o idioma.
- [ ] **Skill editada**: mudar uma linha da `/tarefas` instalada e trocar o idioma: ela fica igual. "Aplicar" no assistente põe a nova em `SKILL.md.novo`; "Remover integrações" guarda a sua em `SKILL.md.bak`.
- [ ] **Caches de pacotes** (Limpeza): tamanhos batem com o Explorer; segurar num deles apaga só aquele; com o Android Studio aberto, o Gradle é recusado com o motivo. "npm, Yarn, uv, pip" fica aqui, não em Caches; com a ilha estreita (~400), o nome aparece inteiro.
- [ ] **Passo Agentes** do assistente: o token vem primeiro; "Encontrado" no cabeçalho mostra o caminho inteiro na dica, também na janela mínima e em inglês.
- [ ] **Editor padrão**: com mais de um editor, Opções › Pastas › "Abrir projetos com" troca o botão dos Projetos e o atalho.
- [ ] **Sem máquina para testar**: Podman, Rancher (moby e containerd), Cygwin e JetBrains foram feitos pela documentação e só passaram em teste puro e na captura `podman`. Quem tiver um deles: a aba Docker lista, reage a iniciar/parar, e nada liga o WSL.
- [ ] **Copilot, Antigravity e opencode**: instalar um (`winget install GitHub.Copilot`, `Google.AntigravityCLI` ou `Anomaly.OpenCode`), entrar na conta e, em Revisar configuração › Agentes de IA, registrar; nele, pedir "liste os quadros da Task Land" e rodar `/tarefas`. As sessões do Copilot e do opencode aparecem na Agent Land (a lista é relida quando a ilha volta à tela, no máximo a cada 5 min) e "Retomar" abre a certa.
- [ ] **Negar uma ferramenta** ao Wooglet: a linha diz "Você não permitiu".
- [ ] **winget** (depois da release, antes do PR): gerar com `scripts/winget-manifest.ps1 -Version 1.3.0`, ligar `winget settings --enable LocalManifestFiles`, instalar com `--manifest`, conferir status line, autostart e MCP, desinstalar e desligar a opção. A atualização de verdade só dá para conferir na versão seguinte.

## 1.2.3: troca de versão (2026-12-22)
Conferido por teste. Com o app instalado:
- [ ] **Versão nova noutra pasta**: abrir a nova, apagar a pasta da antiga e conferir que os limites seguem atualizando (Windows e WSL) e que o app inicia com o Windows.

## 1.2.2: fala do Wooglet entre comandos (2026-12-22)
Conferido por teste (sem mudança de layout). Com o app rodando:
- [ ] **Fala no meio do turno**: num pedido com várias ferramentas, o que ele diz entre os comandos aparece inteiro antes de o turno acabar.

## 1.2.1: registrar agente e processos órfãos (2026-12-22)
Conferido por captura (`docker-win` e `pseudo`, ilha normal e com 2 colunas). Com o app rodando:
- [ ] **Registrar de novo** (Opções › Agentes): depois de registrar, o rótulo fica numa linha só, também com a ilha estreita; ali o "Registrado" vira um ✓ com dica.
- [ ] **Fechar o app** (e também encerrar pelo Gerenciador de Tarefas): com a aba Docker em uso, nenhum `docker events` sobra e a pasta da versão pode ser apagada.

## Wooglet pequenininho e corações `<3` (2026-12-18)
Conferido por captura (`scripts/visual-check.ps1`, cenário base; o passo 00 da Swamp mostra uma amostra de corações): só as telas da Swamp Land mudaram. Com o app rodando:
- [ ] **Tamanho**: o sapo na metade do tamanho de antes, nítido (sem fresta entre pixels) a 100%, 125% e 150%, no escuro e no claro.
- [ ] **Spam de carinho**: clicando sem parar, os `<3` sobem em diagonal ao lado da cabeça, um acima do outro, sem emendar ("<3<3") e sem corte na borda direita; esmaecem antes de sumir.
- [ ] **Clique**: a área do carinho continua em cima do sapo menor (cursor de mão só nele); dormindo, o símbolo na água acorda clicando em qualquer parte dele, também a 125%.
- [ ] **Água e lago**: o `<3` mais novo nasce acima da 1ª fileira da água; no claro, o esmaecido ainda aparece; o lago fica mais leve para a direita.

## Task Land: chave F-n e arquivar (2026-12-18)
Conferido por captura (cenário base): `F-n` nos cartões e no cabeçalho do painel, escuro e claro. Com o app rodando (`scripts/run-dev.ps1`):
- [ ] **Chave**: as tarefas que já existiam ganham F-1…F-n na ordem em que foram criadas; tarefa nova pega o próximo número; clicar no `F-n` do painel copia (cole num chat) e ele fica "Copiada" com ✓ por um instante; no cartão, `F-2 · API` se lê como chave e cliente.
- [ ] **Pesquisa**: digitar `F-3` (ou `f-3`) na pesquisa acha a tarefa.
- [ ] **Arquivar pelo painel**: numa tarefa em Feito, o botão de caixinha (dica "Arquivar") tira a tarefa do quadro e fecha o painel; fora de Feito, o botão não aparece.
- [ ] **Arquivar todas**: no menu da coluna Feito, "Arquivar todas (N)" esvazia a coluna.
- [ ] **Aviso**: depois de arquivar aparece "F-n arquivada" (ou "N tarefas arquivadas") com "Abrir arquivadas", e some sozinho; com o painel estreito, o "Feito ⌄" não perde o ⌄.
- [ ] **Abrir arquivadas**: no menu do quadro, abre `tasks\arquivadas` no Explorer com um `F-n Título.md` por tarefa (checklist, descrição e as imagens aparecendo num visualizador de Markdown).
- [ ] **MCP**: uma IA consegue `tasks_get_task` com `"F-1"`, arquivar com `tasks_archive_task` e ler a pasta `archive_dir` (no WSL, `archive_dir_wsl`).

## #212: Wooglet fantoche (2026-12-18)
Conferido por captura (`scripts/visual-check.ps1`, cenário base): só as telas da Swamp Land mudaram. As rodadas de desenho (R6 a R8) estão em `target/swamp/r6.html`, `r7.html` e `r8.html`. Com o app rodando:
- [ ] **Claro e escuro**: o fantoche atrás da vitória-régia rosa, o lago (traços do wallpaper) até a borda da ilha; no claro, o corpo e a água bem contrastados e o lago não pesando mais que o chat.
- [ ] **Estados**: pensar, usar ferramentas e falar entram e saem sem piscar; uma ferramenta rápida não troca a animação; trocar de ferramenta (ler → editar → comando) não recomeça nada.
- [ ] **Carinho spammável**: clicar várias vezes recomeça o afago e solta mais corações, que se somam (até 15 na tela) e sobem sem travar.
- [ ] **Erro**: o susto uma vez, depois a pose preocupada que respira (e para depois de 60 s).
- [ ] **Dormir e acordar**: ele afunda atrás do palco e vira o símbolo da logo na água, com o Z; clicar no símbolo acorda: ele volta de trás do palco e se espreguiça.
- [ ] **Respirar**: parado por uns 30 s, ele respira e pisca sem parecer um tique; sem nada a fazer por 10 min, fica sonolento e parado.
- [ ] **Animações do Windows desligadas**: poses paradas, sem corações nem respiração.
- [ ] **Ilha pequena** (2 colunas ou 2-3 linhas da grade, e 125%/150%): estreita, o sapo fica menor (pixel de 2) e nada corta à direita; baixa, a cena fica compacta (sem o céu do alto) e o chat aparece.
- [ ] **Lago**: depois do sapo, ele esmaece até a borda e repete a faixa de reflexo, sem costura; no claro, não pesa mais que o chat.
- [ ] **Folha**: toda rosinha e achatada (nada de tutu).
- [ ] **Parado**: respira uns 2 min e depois fica numa pose parada; raras de vez em quando; sonolento aos 10 min.

## v1.0.0: qualquer PC de dev (2026-12-18, trabalho autônomo; tarefa #194)
Conferido por captura (`scripts/visual-check.ps1`): pt-BR idêntico à v0.7.2 pixel a pixel; inglês, pseudo-idioma e o assistente em claro/escuro. O resto precisa de você com o app rodando:
- [ ] **Atualizar a sua instalação**: ao abrir a 1.0, a config é migrada (`[nilo]` vira `[dev]`, módulos `dev`/`agents`, `version = 2`, `setup = 1`), nada muda na tela e aparece um toast "Sua configuração foi mantida…". O backup fica em `%APPDATA%\frog-devland\config.toml.antes-v1`.
- [ ] **Assistente** (Dev › Opções › Revisar configuração): os 7 passos; "Aplicar" registra o MCP e a skill nos agentes marcados; Manutenção: Reparar, Remover integrações e Exportar diagnóstico (o arquivo não tem seu usuário nem caminhos).
- [ ] **1ª execução de verdade** (Windows Sandbox ou outra máquina): config nova nasce com token no MCP, o assistente abre sozinho, "Pular" não volta a abrir.
- [ ] **Inglês**: `language = "en"` e reiniciar: todas as ilhas, dicas, menus nativos e toasts em inglês; datas no formato americano.
- [ ] **Agent Land**: o nome aparece no modo layout; com o Codex instalado, as sessões dele entram na lista (marcadas "Codex") e os limites aparecem embaixo dos do Claude.
- [ ] **Status line**: no assistente, com outra status line sua (ex.: ccstatusline), a opção vem desligada e o texto avisa que ligar troca a sua (guardada para voltar).
- [ ] **MCP com token** (instalação nova): `claude mcp list` mostra o servidor e as ferramentas funcionam; sem o cabeçalho, 401.
- [ ] **Assistente pelo teclado**: Enter avança (e aplica no Resumo), Esc fecha sem gravar (o idioma volta); "Remover integrações" só vai segurando 0,9 s e também desliga a nossa status line (volta a anterior).
- [ ] **Wooglet com token**: em instalação nova (token no MCP), o Wooglet usa o MCP (ex.: `tasks_list_boards`) sem 401.
- [ ] **Instância de teste** (`scripts/run-dev.ps1`): sobe ao lado da sua, sem atalhos globais, MCP na 7458; `scripts/guard.ps1` não acusa nada.
- [ ] **Sem Android** (máquina sem Android Studio, SDK nem emulador): Dev › Desenvolvimento › Windows e Limpeza não mostram os cartões do Android.
- [ ] **Task Land**: rolar a página da tarefa com o checklist não deixa mais a linha clara (fantasma) nos checkboxes.
- [ ] **Janela de configuração**: ícone do sapo na barra de título e na barra de tarefas.
- [ ] **Wooglet mais vivo**: parado, respira em loop (pisca e olha de lado no meio), e a partir de ~20 s quieto, no fim de uma volta, pega mosca, faz ribbit, bolha (uma a cada ~1 min). Sonolento depois de 10 min.
- [ ] **Selecionar no Wooglet**: arrastar sobre uma fala (sua ou dele) seleciona; duplo clique pega a palavra; Ctrl+A e Ctrl+C copiam. Negrito, código e listas continuam formatados.


## I10: Swamp Land (2026-12-17)
- [ ] 1ª mensagem acorda e responde; o sapo muda de humor no fim (etiqueta da persona).
- [ ] Aprovar / Não rodar / "Sempre permitir" (mostra a regra exata); `git push --force` pede segurar 0,9 s e não tem "Sempre permitir".
- [ ] Ferramenta de MCP ou de conector: o cartão mostra o que vai ser enviado (o input), não só o nome.
- [ ] Pergunta (radio alinhado com o texto, 1–9, multisseleção, resposta livre; "Responder" só com escolha ou texto) e Plano (Aprovar; com edições automáticas volta ao Padrão no fim; Pedir ajuste com o texto da caixa).
- [ ] Modos e modelo pelo cabeçalho e Shift+Tab; Esc recusa o cartão, depois interrompe.
- [ ] "Sempre permitir" mostra o aviso com Desfazer; Desfazer pergunta de novo da próxima vez (com resposta em andamento, vale no fim dela).
- [ ] Chat rolado: as bordas esmaecem (em cima sob o cabeçalho, embaixo perto do sapo) em vez de cortar seco. Em 125%, o sapo com pixels iguais.
- [ ] Trocar a escala do Windows com a ilha aberta: o sapo continua com pixels iguais. Trocar a cor de destaque: os efeitos da cena acompanham na hora.
- [ ] Comandos: `/model`, `/permissions`, `/mcp` abrem menu; `/status` mostra o aviso; `/agents` avisa que é só do terminal; digitar `/` não tira o foco da caixa.
- [ ] Mandar dormir logo depois de uma resposta: o mergulho atrás do palco sai inteiro, sem voltar à folha no meio.
- [ ] Conversas do Wooglet não aparecem nas Sessões da Claude Land; as de dias anteriores somem dos transcripts (a `memory/` fica); o diário guarda só o que foi pedido ou importa.
- [ ] Persona: classifica tudo como sapo (pato é impostor), farpa simpática sem repetir bordão; sem farpa em erro, perda de dados ou cansaço; espécie batizada volta no dia seguinte (Catálogo do brejo).
- [ ] Clicar no sapo: afago e corações; dormindo, ele acorda **inteiro** (o símbolo afunda e ele volta de trás do palco) e o carinho vem depois. Mandar mensagem enquanto ele acorda não corta o acordar.
- [ ] Emoções no meio: "valeu" deixa apaixonado, "kkk" rindo, teste que passou orgulhoso, erro preocupado; depois de 10 min parado ele fica sonolento.
- [ ] Teclado: com a caixa vazia, 1 roda, 2 "sempre", Esc não roda; lista do `/` flutua sobre a caixa (sombra na GPU, linha marcada, setas, Tab completa, Enter usa).
- [ ] Enter com turno em andamento põe na fila; "Tirar" devolve o texto à caixa.
- [ ] 20 min parado: guarda o dia e dorme (também com a ilha coberta); escrever acorda e continua a conversa.
- [ ] Limpeza › "Pedir ao Wooglet" manda `/limpeza-pc` (sem apagar o que estava na caixa).
- [ ] "Nova conversa" e fechar o Frog Devland pelo Gerenciador: nenhum `claude.exe` (nem comando que ele rodava) sobrando.
- [ ] Claro e escuro; ilha estreita (estado some abaixo de 460 px, botões quebram linha); animações do Windows desligadas = sapo parado.

## I9: Claude Land (2026-12-17)
- [x] **Ligar** (Limites): pede confirmação; grava a `statusLine` no Windows e no WSL (backup em `%LOCALAPPDATA%\frog-devland\claude-land`). Feito pelo usuário em 2026-12-17.
- [ ] **Limites**: linha compacta como a de Memória da Dev (sem número grande); Sessão e Semana batem com o `/usage`; "renova às…" certo; ≥ 80% em amarelo, ≥ 95% em vermelho.
- [ ] **Avisos**: toast ao passar de 80% e 95% (uma vez por faixa) e "renovado" no reset; desligando "Notificações" nas Opções, nada aparece.
- [ ] **Sem a aba Uso** (2026-12-17): Limites em cima e Sessões direto embaixo, sem seletor.
- [ ] **Sessões**: alfinete fixa no topo ("Fixadas") e solta; abertas (só as do Windows) com bolinha; as do WSL com "WSL"; ▷ retoma no Terminal (no WSL, na distro).
- [ ] **WSL desligado**: a ilha não religa a distro (nem ao ligar/desligar a status line); os números do WSL já lidos continuam.
- [ ] **··· › Desligar**: "Desligando…" e devolve a status line anterior (Windows; WSL só com a distro rodando).
- [ ] Claro e escuro; ilha estreita (3 colunas): cabeçalho de Limites numa linha só.

## I8.3: tela cinza no resize e hierarquia visual (2026-12-12)
Arrasto refeito (o laço modal do Windows parava o app): conferido com mouse real (grade na tela em 34 ms, com o botão apertado) e validado pelo usuário. Mensagens simuladas não bastam para testar isto.
- [x] **Clicar na borda sem arrastar** (rápido e devagar, várias vezes): nada fica na tela.
- [x] **Arrasto de borda**: a grade aparece na hora com o destino destacado, as ilhas só mudam ao soltar e caem no lugar mostrado; Esc ou botão direito cancela; a Dev preenche as células e a borda de baixo vale.
- [ ] **Checklist com texto longo**: quebra alinhado, a caixa fica na 1ª linha.
- [x] **Win+Shift+G**: mesmo visual; mover, redimensionar, Enter salva, Esc cancela; duas vezes rápido não deixa nada na tela.
- [ ] **Task Land**: cliente em legenda acima do título; "Feito" discreta, sem data vermelha/amarela; total ao lado do nome do quadro (sem a aba "Quadro").
- [ ] **Menu ··· da coluna › Coluna de concluídas**: marca e desmarca; renomear "Feito" não desmarca.
- [ ] **Painel**: status só no cabeçalho (⌄ abre o menu); "Segure para excluir" só fica vermelho enquanto segura.
- [ ] **Docker**: projetos com algo rodando no topo; ▷ neutro; ⏹ é um quadrado cheio (também em Portas, Processos e Serviços); no trilho, só a bolinha.
- [ ] **Desenvolvimento › WSL**: barra de memória sobre o limite do `.wslconfig`; botão "Abrir terminal" (a dica mostra o perfil).
- [ ] **Opções › Layout**: os três gestos/atalhos.
- [ ] **Ilha estreita** (~400 a 600): "Nova tarefa", filtro, excluir e ✕ continuam visíveis, também com o painel aberto.
- [ ] **Task Land, campos novos**: digitar e clicar fora cria; Esc descarta; "Nova tarefa" do topo fechada sem escrever some.
- [ ] **Descrição**: editar a de uma tarefa e clicar direto em outro cartão: cada uma fica com o seu texto.
- [ ] **Pesquisa sem resultado**: aviso "Nada encontrado" com "Limpar".
- [ ] **Tema claro**: nenhuma mancha cinza sobre o painel da tarefa; "Parado" e "Vazio" legíveis; listas das Opções no estilo do Windows 11.
- [ ] **Hover** em ⏹, ⏻, lixeira e "Segure para…"; CPU/GPU ≥ 80% com o valor colorido.

## I4.6: aba Processos (2026-12-08)
- [ ] Trilho na ordem **Geral, Desenvolvimento, Projetos, Docker, Processos, Limpeza, ⚙ Opções**. No topo da aba, seletor de sub-abas em texto com a pílula de destaque embaixo do ativo (estilo SelectorBar do Win11).
- [ ] **Apps › Janelas**: linhas mais altas (48) com ícone 24; as mesmas janelas da barra do Windows, com o ícone de cada uma, título e `.exe` (· minimizada). Abrir/fechar um app atualiza a lista; a ordem não muda ao trocar de janela.
- [ ] Clique numa linha traz a janela para frente (restaura se minimizada).
- [ ] **Apps › Bandeja**: Discord, Steam, Slack etc. que estão só perto do relógio (sem janela) aparecem com ícone e nome; quem tem janela fica só em Janelas. Clique abre o app (ex.: Discord volta a janela); botão direito: Abrir, Abrir local do arquivo, Encerrar processo (apps da Store, ex.: Teams/1Password: só Encerrar).
- [ ] **Botão direito**: menu do Windows (claro/escuro conforme o tema) com Trazer para frente, Minimizar, Maximizar/Restaurar, Nova janela, Abrir local do arquivo, Fechar janela, Encerrar processo. Clicar fora fecha o menu. Cada item funciona.
- [ ] **Processos**: cabeçalho Nome · CPU · Memória; clicar em CPU ou Memória ordena. Linhas com ícone 20, nome "(N)" e barrinha de uso da coluna ordenada embaixo; CPU e Memória batem com o Gerenciador de Tarefas (todos os processos: ver rodada 2).
- [ ] Segurar ⏹ encerra o grupo inteiro (teste com 2 Blocos de Notas). Processo de administrador (também pelo "Encerrar processo" do menu de Apps): aviso "Não foi possível encerrar" por uns segundos, no topo do painel. Processos do sistema (csrss, lsass, svchost…) sem botão.
- [ ] O ícone de Processos no trilho (chip) se distingue dos outros; ícones dos apps nítidos a 100/125/150%.
- [ ] Colunas CPU e Memória alinhadas à direita em todas as linhas (também nas sem ⏹); "(N)" não empurra as colunas.

## I4.6 rodada 2: pesquisa, todos os processos, Serviços, seletor padronizado (2026-12-09)
- [ ] **Seletor de sub-abas igual em todo o app**: Desenvolvimento (WSL | Windows), Projetos (WSL | Windows, agora no topo, fora do cartão) e Processos (Apps | Processos | Serviços). Padrões em `docs/DESIGN.md`.
- [ ] Ordenar por CPU/Memória **sem setinha**: só a coluna ativa fica em texto normal.
- [ ] **Processos**: todos aparecem (inclusive os parados em 0%), rolando.
- [ ] **Pesquisa** (Processos e Serviços): clicar na caixa e digitar filtra na hora; o × limpa; Esc, Enter ou clicar em outra janela devolvem o foco (nada fica "preso" na ilha). Cada sub-aba guarda a sua pesquisa.
- [ ] **Serviços**: em execução primeiro, depois A–Z; bolinha verde/cinza; "nome · PID". ▷ inicia um parado; segurar ⏹ para um em execução. Sem admin, o Windows pede a confirmação (UAC); recusar mostra "Cancelado no pedido de administrador".

## Renderizador CPU (tiny-skia) como padrão (2026-12-08)
- [x] Aparência no tiny-skia aprovada pelo usuário em execução (25,6 MB privados).
- [x] **Opções › Aparência**: linha "Renderizador" (CPU | GPU); trocar para GPU mostra "Reinicie para aplicar" no cabeçalho; reiniciar volta o Mica/Acrylic e a linha "Material".
- [x] Na CPU: tema claro também fica com fundo sólido claro (nada escurecido), cantos arredondados do Windows.

## Terminal WSL, Recentes e Android (2026-12-08)
- [x] **Projetos › WSL › Terminal** (na linha ou na trilha): abre uma aba do Windows Terminal já na pasta (`pwd` confere), com a aparência do perfil "Terminal do WSL".
- [x] Lado Windows › Terminal continua abrindo o MSYS na pasta.
- [x] **Projetos** sem o painel Recentes: só o cartão da lista.
- [x] **Desenvolvimento › Windows**: Atalhos, **Android Studio** (uma linha: estado Aberto/Fechado/Não encontrado + Abrir), **Emuladores** ("N ligados" ao lado do título, atualizar à direita, linhas dos AVDs), Ferramentas, Variáveis.

## Opções › Canto da tela (2026-12-07)
- [ ] Os 4 cantos (telinha com o quadradinho; o atual em destaque) movem a ilha na hora; a escolha fica em `anchor` na config.
- [ ] Embaixo, a altura cresce para cima; em cima, para baixo. Nada sai da área de trabalho (barra de tarefas).
- [ ] À esquerda, a borda que alarga é a **direita**; à direita, a esquerda.

## I4.4: aba Limpeza (2026-12-07)
- [ ] Trilho: Geral, Desenvolvimento, Docker, Projetos, **Limpeza** (lixeira) e ⚙ Opções.
- [ ] **Disco C:**: livre/total batem com o Explorer; a barra muda de cor com o disco cheio.
- [ ] **Caches**: tamanhos ≈ Propriedades das pastas (só o que tem, sem previsão do que sai; Temp e despejos apagam só o que tem +1 dia); valores alinhados numa coluna em todos os painéis. Docker mostra só o tamanho de cada tipo.
- [ ] Segurar **limpar os caches**: "Limpando os caches…", os tamanhos caem, o livre do C: sobe e aparece "Última limpeza: hoje · caches · +X". `~\.cache` não é tocado.
- [ ] **Docker** com o WSL ligado: números batem com `docker system df`; erro tem "Tentar de novo"; segurar limpa imagens soltas e cache de build (containers e volumes intactos). WSL desligado: aviso com "Ligar", nada liga sozinho.
- [ ] **Emuladores**: tamanho de cada AVD bate com a pasta `.avd`. Wipe (destrutivo, só se quiser): emulador fechado → segurar apaga os dados ("Apagando…" na linha); ligado → lixeira desabilitada com a dica.
- [ ] **Claude Code**: "Limpar com o Claude" abre a aba "Limpeza" no Windows Terminal em `%LOCALAPPDATA%\frog-devland\claude`, rodando `/limpeza-pc`; o Claude lê `%APPDATA%\frog-devland\limpeza\NOTAS.md` (histórico desta máquina) e o atualiza no fim.
- [ ] Ao clicar: "Abrindo o Claude Code…" e o botão some até o Terminal abrir (2 cliques não abrem 2 abas). Erro aparece no próprio painel do Claude. Sem `claude.exe` (ou `nilo.claude` inválido): aviso "claude.exe não encontrado" no painel.
- [ ] 1ª vez em outra máquina: `NOTAS.md` nasce com as seções vazias; edite-o e clique de novo: não é sobrescrito.
- [ ] **Rolagem**: abrir Docker/Limpeza enquanto o WSL liga não faz o conteúdo pular para o lado (a barra de rolagem flutua sobre o conteúdo).
- [ ] Janela estreita: rótulos dos botões de segurar não quebram linha.

## I4.3: Desenvolvimento em sub-abas WSL | Windows (2026-12-07)
- [ ] **Trilho**: Geral, Desenvolvimento, Docker, Projetos e ⚙ Opções, todos juntos (o Android saiu do trilho).
- [ ] **Desenvolvimento › WSL**:
  - [ ] Cartão da distro: estado; Rede (Limite só sem a barra de memória, I8.3), WSL e Kernel em grade de 2 colunas; botões (terminal/Ligar e ⏻) na largura toda.
  - [ ] **Disco**: barra "Em uso" (df) sobre o ocupado no Windows, que bate com o "Tamanho em disco" do ext4.vhdx; WSL desligado mostra "No Windows"; meta "esparso" se sparseVhd; sem texto de "recuperável".
  - [ ] **Compactar**, disco esparso: com o WSL ligado e sem UAC, "Liberando o espaço livre…" e depois o ocupado cai na barra (sem texto de resultado). Durante a liberação, o ⏻ do WSL fica bloqueado.
  - [ ] **Largura**: abaixo de 560 px as grades (infos e Ferramentas) têm 1 coluna e nada fica cortado; a 1600 px os cartões ocupam a largura toda (nada preso à esquerda).
  - [ ] **Compactar**, disco normal: com o WSL desligado, UAC do diskpart; ao final, o ocupado cai na barra. Só erro vira texto (vermelho) no cartão.
  - [ ] **Ferramentas** em grade de 2 colunas.
  - [ ] **Compactar** ocupa a largura toda do cartão Disco (como os botões da distro).
- [ ] **Desenvolvimento › Windows**:
  - [ ] Atalhos: MSYS, Terminal e VS Code (que respeita `nilo.vscode`).
  - [ ] **Android**: cartões "Android Studio" (● Aberto/Fechado/Não encontrado + Abrir) e "Emuladores" ("N ligados" no meta, ↻ à direita; ▷ e segurar ⏻).
  - [ ] Ferramentas em grade; Variáveis/PATH com copiar.
- [ ] A sub-aba escolhida continua a mesma ao trocar de aba e voltar.
- [ ] **Indicador do trilho**: a barrinha de destaque fica na borda esquerda do trilho, afastada do ícone (fora do fundo do item ativo), e ainda desliza ao trocar de aba.

## I4.2: Dev v4 — Desenvolvimento, Opções, portas, atalho (2026-12-07)
Deixei **Iniciar com o Windows** ligado (registro `HKCU\…\Run`, aponta para `target\release\frog-devland.exe`).
- [ ] **Trilho**: Geral, Desenvolvimento, Docker, Android, Projetos e ⚙ Opções separada no rodapé; o 1º ícone na altura do ícone do 1º cartão.
- [ ] **Geral › Portas**:
  - [ ] A lista bate com `netstat -ano` (sem as do sistema e sem as ≥ 49152).
  - [ ] 🌐 abre o `localhost`.
  - [ ] Segurar ⏹ encerra o processo. As portas do WSL sem container não têm esse botão.
  - [ ] Containers com porta publicada aparecem como ":3000  nome · Docker" (bolinha de destaque); segurar ⏹ para o container.
- [ ] **Desenvolvimento**:
  - [ ] As versões batem com `<x> --version` (WSL e Windows).
  - [ ] PATH expande e o botão copia.
  - [ ] **Compactar**: ver I4.3 (esparso × normal).
  - [ ] MSYS e os apps (VS Code, Studio, Terminal) abrem.
- [ ] **Docker**:
  - [ ] Os parados aparecem (até 30) e ▷ inicia.
  - [ ] Nos detalhes, **Logs** abre o Windows Terminal e **Reiniciar** funciona.
  - [ ] No grupo do projeto: ▷ sobe todos e segurar ⏹ para todos, com os botões alinhados com os das linhas.
- [ ] **Projetos**:
  - [ ] Branch do git aparece em cada pasta.
- [ ] **Opções**:
  - [ ] Cada controle grava em `config.toml`/`theme.toml`, mantendo os comentários, e a ilha muda na hora.
  - [ ] Pastas pelo seletor do Windows (a do WSL só com ele ligado).
  - [ ] "Iniciar com o Windows" aparece em Configurações › Apps › Inicialização.
- [ ] **Win+Shift+D** traz a ilha por cima de tudo; clicar em outra janela a devolve ao desktop. Com um jogo por cima depois disso, a coleta volta a pausar (o log mostra "coleta pausada").
- ~~**Largura**: puxar a borda esquerda alarga (não fica menor que 400 nem maior que 1600); a largura permanece depois de reiniciar.~~ (substituído pela grade na I5)
- [ ] **Notificações "Frog Devland"**:
  - [ ] container que parou fora da ilha (vários viram um aviso só);
  - [ ] emulador pronto;
  - [ ] WSL desligou sozinho;
  - [ ] desligando nas Opções, param.

## I4.1: Dev v3, trilho lateral, compacta, altura pelo conteúdo (2026-12-07)
A sua config agora tem `size = [400, 640]` (640 é o teto).
- [ ] **Trilho** à esquerda:
  - 4 ícones; a dica com o nome aparece à direita depois de 0,5 s.
  - O indicador rosa desliza ao trocar de aba, e o item ativo muda de tom ao passar o mouse.
  - O Docker mostra o número de containers ativos, ou um ponto cinza com o WSL desligado. O Android mostra um ponto verde com emulador ligado.
- ~~**Altura**: a ilha cresce e encolhe ao trocar de aba e quando chegam ou saem itens, sempre com o topo fixo. Acima de 640 o conteúdo rola. Não aparece barra de rolagem sem necessidade (inclusive em 125% e 150%).~~ (substituído na I8.3: preenche as células)
- [ ] **Padrão**: em todas as abas, o texto do título do cartão e o das linhas começam no mesmo x. Os ícones da direita (↻, ▷, ⏹, ›) ficam na mesma coluna, e o espaço embaixo do último item é igual em todos os cartões.
- [ ] **Geral**:
  - [ ] O ⏻ fica com contorno ao lado de Ubuntu e MSYS; segurá-lo enche de vermelho.
  - [ ] Métricas em linhas: nome, valor e gráfico/barra lado a lado.
- [ ] **Avisos** (WSL desligado, Docker parado…): ocupam uma linha dentro do cartão, com o botão à direita. Trocar entre carregando, aviso e lista não faz a ilha pular.
- [ ] **Docker**: a seta de expandir fica na última coluna, depois do ⏹.
- [ ] **Android Studio**: cartão de uma linha, com o estado e o botão **Abrir**.
- [ ] **Tema claro**: o hover e o item ativo do trilho continuam visíveis.
- [ ] **Estado padronizado**: no WSL e no Android Studio aparece "● Ligado/Aberto/Fechado" logo depois do título; a direita do cartão fica só para ações (Abrir, ↻).
- [ ] **Sem espaço vazio**: quando o conteúdo é mais baixo que o trilho (Docker vazio, Projetos com poucas pastas), o último cartão estica até a base do trilho.
- [ ] **Ícones distintos**:
  - [ ] Trilho: casa (Geral), pacote (Docker), celular (Android), biblioteca (Projetos).
  - [ ] Títulos: Emuladores com ícone de dispositivos.
  - [ ] Itens: emuladores e containers com bolinha de estado; avisos com ⓘ (vazio) ou ⚠ (erro).

## I4: Dev v2, abas Geral · Docker · Android · Projetos (2026-12-07)
A sua config ganhou `size = [400, 560]`, `msys_profile`, `projects` e `projects_wsl`. Não liguei o WSL nem testei nada no seu Docker ou nos seus emuladores.
- [ ] **Abas**: o indicador rosa desliza ao trocar; o hover da aba aparece; o selo do Docker é só uma bolinha (I8.3; cinza com o WSL desligado); "Android ●" fica verde com um emulador ligado.
- [ ] **Geral**: com o WSL desligado aparecem **Ligar** e **MSYS** (MSYS abre o Oh My Zsh no Windows Terminal). Com ele ligado: **Ubuntu** e **MSYS**, e "Segure para desligar" embaixo. Ao desligar, o botão esmaece e a barra corre.
- [ ] **WSL desligado** nas abas Docker e Projetos › WSL: cartão "WSL desligado" com **Ligar WSL**. Ao clicar, mostra "Ligando o WSL…" com barra; quando sobe, a lista carrega sozinha.
- [ ] **Docker** (com o WSL ligado):
  - [ ] Containers ativos agrupados pelo projeto do compose, com bolinha verde, nome, imagem e a 1ª porta (`:3000`).
  - [ ] Clicar na porta abre `http://localhost:3000`.
  - [ ] Clicar na linha mostra Status, ID, Imagem e todas as portas.
  - [ ] **Segurar ⏹** enche de vermelho, depois mostra "Parando…" e o container some da lista.
  - [ ] Subir ou derrubar um container fora da ilha atualiza a lista em menos de 1 s.
  - [ ] Sem Docker instalado ou com o serviço parado, aparece um aviso com **Tentar de novo**.
- [ ] **Android**:
  - [ ] Cartão do Android Studio (Aberto/Fechado, **Abrir**).
  - [ ] Lista dos AVDs: flutter_emulator API 36 e Pixel 10 API 37.
  - [ ] **▷ Ligar** mostra "Iniciando…" até o boot terminar e então "● Ligado".
  - [ ] **Segurar ⏻** mostra "Desligando…" e o emulador fecha.
- [ ] **Projetos**:
  - [ ] Seletor Windows | WSL.
  - [ ] Clicar numa pasta entra nela; a trilha `projects › …` permite voltar.
  - [ ] Passar o mouse mostra **VS Code**, **Terminal** (MSYS no Windows, Ubuntu no WSL) e **Explorer**, e nada na linha se mexe.
  - [ ] Pastas com git ficam com o ícone rosa e o chip "git".
  - [ ] O VS Code abre as pastas do WSL pelo Remote-WSL.
- [ ] **Carregando**: as linhas-esqueleto com brilho têm o mesmo tamanho da lista pronta (nada pula).
- [ ] **Coluna da direita**: os ícones ↻ dos cabeçalhos alinham com os ▷ e › das linhas.
- [ ] **Tema claro**: o hover das linhas e dos botões de ícone fica visível; o chip rosa de porta e o ▷ ficam legíveis.
- [ ] **Desempenho**: com um jogo em tela cheia por cima, nada anima e o vigia do Docker cai (o log mostra "coleta pausada"). Com a ilha visível e o WSL ligado, o WSL não desliga sozinho por ociosidade, por design (o `docker events` o mantém).
- [ ] Opcional (cheque técnico): depois de atualizar o Docker algumas vezes, `wsl -d Ubuntu -- pgrep -af "docker events"` mostra no máximo 1 processo, sem órfãos.

## I0–I3: ilhas no desktop, visual Windows 11, ilha Dev (2026-12-06)
Escopo mudou (ADR 0002): o Frog Devland **não mexe mais na barra do Windows**. Sua config foi trocada (backup: `%APPDATA%\frog-devland\config.toml.bak-ilhas`).
- [ ] Barra do Windows normal (as duas telas), sem nada do Frog Devland por cima.
- [ ] Ilha **Dev** no canto superior direito do monitor principal, **atrás das janelas**. Win+D (mostrar área de trabalho): ela fica por cima do desktop.
- [ ] Texto do botão rosa (Terminal/Ligar) preto no modo escuro, branco no claro (padrão do Windows 11).
- [ ] Material igual ao da barra: com "Efeitos de transparência" ligados (Configurações → Personalização → Cores) a ilha fica **acrílica** como a barra; desligando, fica sólida — na hora.
- [ ] Coleta pausa quando ninguém vê a ilha (app maximizado/jogo por cima, tela apagada, Win+L) e volta ao reaparecer: no log, "coleta pausada/retomada"; os gráficos ficam com um "degrau" no intervalo.
- [ ] Fundo acrílico/sólido como a barra, cantos e borda do Windows 11, fonte Segoe UI Variable. Trocar claro/escuro e a cor de destaque em Configurações → Personalização → Cores: a ilha acompanha na hora.
- [ ] **WSL · Ubuntu**: "Ligado"/"Desligado" e memória batem com o Gerenciador de Tarefas (processo `VmmemWSL`).
- [ ] **Terminal** abre o Windows Terminal no perfil Ubuntu. **Segure para desligar**: o botão enche de vermelho enquanto segura (~1 s); soltar antes cancela; ao completar mostra **"Desligando…"** com a barra animada até o status virar "Desligado". Desligado: aparece **Ligar**.
- [ ] **Sistema**: CPU %, Memória (usada/total), GPU % e temperatura, VRAM batem com o Gerenciador de Tarefas; gráficos de CPU/GPU andam a cada segundo (enchem da direita para a esquerda); barras ficam amarelas ≥ 80% e vermelhas ≥ 95%.
- [ ] Sem título "Dev" e sem engrenagem. Editar `%APPDATA%\frog-devland\config.toml` muda a ilha na hora (ex.: `anchor`, `monitor = "all"`).
- [ ] Com `monitor = "all"`: uma ilha por monitor; desligar/religar o 2º monitor tira/põe a cópia. (Bug conhecido: "segurar" anima na cópia errada → I7.)
- [ ] Com `monitor = "secondary"` (sua config agora): uma ilha só, no monitor ao lado; "Segure para desligar" enche, mostra "Desligando…" e o WSL desliga.
- [ ] Fundo acrílico mais escuro (`tint = 0.6` em `theme.toml`; 0 = acrílico puro, 1 = sólido) e cartões de info **mais escuros que o fundo** no modo escuro, com contorno claro sutil.
- [ ] Com `web-colors` (mistura de cor igual à do Windows): área dos gráficos e trilho das barras discretos (não "faixa cinza clara"); botão "Segure para desligar" com peso de botão do Win11; no modo claro, textos secundários legíveis.
- [ ] Alt-tab rápido sobre a ilha não pausa a coleta (só após 3 s coberta); ao descobrir, volta na hora.
- Nota: a Dev não aparece por cima de apps em tela cheia (ex.: Parsec) — fica no desktop, por design.

---
Histórico (escopo antigo: substituir a barra — código removido; itens abaixo não valem mais).
Acumulado enquanto trabalho de forma autônoma. Marque `[x]` ou anote o que viu. Mais recente embaixo.

## M3 — `core.windows` (2026-12-05)
- [ ] **Dock cresce/encolhe?** No meu teste sim (154 → 202 → 250 → 202 px). Se não com você: anote o app e como abriu/fechou.
- Aviso: meu teste abriu uma aba vazia no seu Bloco de Notas (pode fechar; seu documento não salvo ficou intocado).
- [x] Borda e cantos sem serrilhado (fundo preto) — validado.
- [x] Contorno e pílula âmbar, clique foca/minimiza/restaura — validado.

## M4 — `core.launcher` (2026-12-05)
Pus o **Explorador de Arquivos** fixado no seu `config.toml` (seção `[launcher]`) para demonstrar.
- [ ] Explorador aparece primeiro no dock, com um **separador fino** antes dos apps abertos. Fechado: sem pílula.
- [ ] Clique no Explorador fechado → abre. Aberto → mesmo tile (não cria tile duplicado) com pílula.
- [ ] Um tile por app: duas janelas do Chrome = **um** tile. Clique com o app em foco alterna entre as janelas.
- [ ] Botão do meio num tile → abre outra instância.
- [ ] Fixe algo seu (ex.: Chrome) editando `[launcher] pinned` com o Frog Devland aberto: aparece na hora (hot-reload).
- [ ] App da Store via `aumid` (ex.: Terminal `Microsoft.WindowsTerminal_8wekyb3d8bbwe!App`) abre e agrupa.
- [ ] Pílula cinza visível no escuro; tiles com e sem pílula alinhados.
- [ ] App sem ícone: inicial do app, proporcional ao tile; minimizado só esmaece a cor.
- [ ] Segurança: `exe` fixado só aceita `.exe` (`.bat`/`.lnk` dão erro no log, config anterior mantida).

## M5a — relógio e Iniciar (2026-12-05)
Adicionei `core.start` no início do dock no seu `config.toml`.
- [ ] Tile do Iniciar (logo do Windows; ver pós-M5a) à esquerda; clique abre/fecha o menu Iniciar (também com `--replace`).
- [ ] Relógio à direita: `HH:MM` sobre `sáb 05/12`, troca na virada do minuto, sem o dock "pular" de largura.
- [ ] Depois de suspender o PC: a hora corrige em até 1 min (limitação conhecida, corrijo no M5b).
- [ ] Centro da hora/data na altura do centro dos tiles (não abaixo).
- [ ] Com `--replace`: abrir o Iniciar várias vezes não faz a taskbar nativa piscar/voltar.
- [ ] (Opcional) `edge = "left"`: Iniciar alinhado aos tiles; relógio mostra só a hora sem transbordar.

## Ajustes pós-M5a: pesquisa, animação, ícones (2026-12-06)
- [ ] Abrir a **Pesquisa** (Win+S ou o ícone) **não** cria tile no dock. Idem Iniciar, central de ações e configurações rápidas.
- [ ] Abrir/fechar um app: o painel **desliza** até o novo tamanho (~160 ms), sem "pulo". Muitos apps em sequência rápida também.
- [ ] Ao encolher, nenhuma faixa transparente fica "presa" na ponta depois da animação.
- [ ] Se achar a animação lenta/rápida: `[motion] resize_ms` no `theme.toml` (0 desliga; o "Efeitos de animação" do Windows também desliga).
- ~~Botão Iniciar agora usa o **logo do Windows do Phosphor Icons** (conjunto gratuito, MIT): centrado no tile? Achou bonito? (Mesmo conjunto vai nos ícones de volume/wifi/bateria do M5b.)~~ (substituído na rodada 3: logo desenhado)
- [ ] Abrindo um app (dock cresce): os tiles atuais deslizam um pouco e o novo entra pela direita. Fechando: os restantes "assentam" logo no 1º frame e só a borda desliza. Se incomodar, me diga (dá para ancorar os tiles, mas é mais trabalho no layout do iced).
- [ ] Nenhum tile passa por cima do contorno/cantos durante a animação.
- [ ] Logo do Iniciar parece **menor** que os ícones dos apps ou levemente à esquerda/acima? (O desenho do logo tem perspectiva; medi ~1 px.) Se sim, aumento/compenso só ele.
- Nota: com `backdrop = "mica"`/`"acrylic"` a animação fica desligada (o vidro do DWM cobre a janela inteira).

## Rodada 2: separadores, Iniciar, animação sem engasgo (2026-12-06)
**Liguei `replace_taskbar = true` no seu `config.toml`**: a barra do Windows some enquanto o Frog Devland roda. Para voltar: Ctrl+Alt+F12 (com Fn), ou ponha `false` e reinicie o Frog Devland.
- [ ] Animação **sem engasgo**: a janela do dock não se move mais (o engasgo era o Windows mostrando 1 frame do desenho antigo no lugar novo).
- [ ] **Clique fora do painel** (na mesma faixa de altura, à esquerda/direita do dock) chega no que está atrás (desktop/janela).
- [ ] **Linha fina** entre Iniciar | apps | relógio e entre fixados | abertos; respiro maior dos dois lados. Cor ok? (`separator` opcional no `theme.toml`.)
- ~~**Iniciar** do topo do tile até o pé da pílula dos vizinhos, com o logo do mesmo tamanho dos ícones dos apps: ficou harmônico?~~ (substituído na rodada 3: Iniciar do tamanho dos apps)
- ~~Janelas maximizadas param acima do dock~~ (substituído pelo M5b: só com `reserve = true`).
- [ ] (Opcional) Com `backdrop = "mica"`/`acrylic`: o dock aparece com cantos arredondados? (A região é retangular; se ficar reto, troco por região arredondada.)
- [ ] Tema claro: a linha separadora aparece (padrão 75%)? No escuro fica discreta?

## M5b: dock por cima dos apps + ocultar automático (2026-12-06)
O dock **não reserva mais espaço**: janelas maximizadas usam a tela toda e o dock fica por cima.
- [ ] Maximize um app: o dock **desliza para baixo** e some. Encoste o mouse na **borda de baixo, na altura do dock**: ele volta; tire o mouse: some de novo.
- [ ] Com a área de trabalho livre (nada encostando), o dock fica visível.
- [ ] Arrastar uma janela por cima do dock: ele some na hora; tirar a janela de cima: volta.
- [ ] Minimizar o app que cobria: dock volta.
- [ ] Ritmo do deslizar (mesmo `motion.resize_ms`).
- Opções do dock (`autohide`, `reserve`): ver comentários no `config/config.example.toml`.
- [ ] **Volta sem engasgo** (corrigido 2026-12-06: um "mouse saiu" falso no começo da volta congelava o painel por até 300 ms). Encoste o mouse na borda várias vezes, rápido e devagar.
- [ ] Saída acelera (some "limpo"); volta desacelera (chega suave). Tirar o mouse de raspão não faz o dock piscar.

### Tela cheia e ilhas no desktop (2026-12-06)
- [ ] **Jogo em tela cheia** (exclusivo e "sem borda"/borderless): nada do Frog Devland aparece, nem encostando o mouse na borda de baixo. Ao sair (Alt+Tab), tudo volta.
- [ ] **Vídeo em tela cheia** (YouTube F11 / botão de tela cheia): idem.
- [ ] App **maximizado** normal (não tela cheia): o dock só se oculta (intellihide) e volta com o mouse — não some de vez.
- [ ] A ilha "dev" (canto superior direito) fica **atrás** das janelas: abrir um app por cima a cobre; clicar nela não a traz para frente.
- [ ] Win+D (mostrar área de trabalho): a ilha **aparece por cima do desktop**; ao abrir/focar um app, volta para trás.
- [ ] App com moldura própria maximizado (Discord, Spotify, VS Code): **não** conta como tela cheia (o dock só faz o intellihide).
- [ ] Vídeo em tela cheia no 2º monitor (se tiver): a barra do monitor principal continua.
- [ ] Sair da tela cheia com o mouse sobre onde fica o dock: ele volta normal, sem ficar "preso" visível nem aparecer 1 frame fora do lugar.

## M5c: painel lateral (2026-12-06)
Adicionei a ilha `painel` (esquerda-centro) no seu `config.toml`, com `autohide = "overlap"`. Backup: `config.toml.bak-m5c`.
- ~~Painel com **rede** e **volume** (ícones Phosphor). Clique no volume = mudo (ícone muda); **roda do mouse** sobre ele = volume ±2%. Clique na rede = configurações de rede.~~ (substituído na rodada 3)
- [ ] Trocar volume pelo teclado/Windows: o ícone acompanha (alto / baixo / zero / mudo). Trocar fone/caixa (dispositivo padrão): continua funcionando.
- ~~Wi-Fi (se usar): ícone com o nível do sinal; sem internet = wifi com X. Cabo: ícone de rede; cabo sem internet = globo com X.~~ (substituído na rodada 3)
- [ ] **Arrastar** o painel pelo fundo (fora dos botões): ao soltar, encaixa na posição mais próxima (cantos e meios das bordas). Topo/base = horizontal; laterais = vertical.
- [ ] Reiniciar o Frog Devland: o painel volta onde você deixou. (Apagar `%LOCALAPPDATA%\frog-devland\state.toml` volta à config.)
- [ ] Janela encostando no painel: ele **recolhe para o lado** (como o dock); mouse na borda daquele lado traz de volta.
- [ ] Sem `autohide`, a ilha fica no desktop (atrás das janelas).
- ~~Ícones do painel em **Bold** (traço grosso): nítidos a 100%/125%/150%? Volume com **barrinha âmbar** de nível; mudo/sem rede ficam **apagados** (cinza).~~ (substituído na rodada 3)
- [ ] Passar o mouse no **fundo** do painel mostra o cursor de "agarrar". Ao soltar, ele **entra deslizando** da borda nova (sem salto).
- [ ] Tiles do painel do mesmo tamanho dos do dock (40).

## M5c rodada 2: ícones Lucide + flyout estilo Windows (2026-12-06)
Diagnóstico ligado (`DEVLAND_TRACE=1`): cada esconder/mostrar do dock/painel vai para `%LOCALAPPDATA%\frog-devland\frog-devland.log` com "anima=…" e "fim do deslize em N frames". No que registrei, **todos animaram** (37–53 frames, monitor ~240 Hz).
- [ ] Ainda vê o painel sumir/aparecer **seco**? Se sim, me diga a hora aproximada (olho o log daquele momento).
- ~~Ícones **Lucide** (traço arredondado) no painel e no flyout: melhorou?~~ (substituído na rodada 3)
- ~~Clique em rede ou volume no painel: abre o **flyout** ao lado do painel (como as Configurações Rápidas). Clicar fora, Esc ou clicar de novo no tile fecha.~~ (substituído na rodada 3)
- ~~**Atalhos**: Bluetooth liga/desliga de verdade (ícone em âmbar = ligado). Wi-Fi idem (se tiver adaptador). Avião e Luz noturna abrem a página das Configurações.~~ (substituído na rodada 3)
- ~~**Volume**: slider muda o volume na hora; ícone à esquerda = mudo; **saídas** listadas (headset, JBL, monitores): clicar troca a saída padrão (✓ na atual).~~ (substituído na rodada 3)
- ~~**Rede**: "Cabo conectado · Internet"; seta abre as configurações de rede. Com Wi-Fi: redes próximas, cadeado = protegida, clicar numa rede salva conecta; rede nova abre a lista do Windows.~~ (substituído na rodada 3)
- ~~Engrenagem no rodapé abre as Configurações.~~ (substituído na rodada 3)

## M5c rodada 3: ícones do Windows + painel por tile (2026-12-06)
Conferido por capturas do renderer (tela bloqueada): alinhamento em grade de 24/16 DIP, ícones 20/16.
- [ ] Painel com 3 tiles na vertical: **rede, som, ⋯**. Cada um abre o próprio painel ao lado; mesmo tile, clicar fora ou Esc fecha; outro tile troca.
- [ ] Ícone de rede igual ao da barra do Windows: cabo / cabo com alerta (sem internet) / barras de Wi-Fi (com alerta sem internet) / globo bloqueado (sem conexão).
- [ ] **Rede**: Modo avião (e Wi-Fi, com adaptador); "Cabo conectado / Acesso à internet"; redes próximas com "Protegida"/"Aberta" e ✓ na atual.
- [ ] **Som**: mudo, slider com %, saídas com nome legível ("JBL Go 3 / Alto-falantes"), ✓ na padrão; roda sobre o tile = ±2%.
- [ ] **⋯**: Bluetooth liga/desliga; Luz noturna abre as Configurações. Engrenagem do rodapé abre a página do painel.
- [ ] Iniciar do tamanho dos apps, logo de 4 quadrados reto e nítido a 100/125/150%.
- [ ] Painel lateral agora tem `size = [58, 154]` (já ajustei seu `config.toml`).
- [ ] Painel desliza **e esmaece** do lado do painel lateral ao abrir e volta deslizando/esmaecendo ao fechar (clique fora, Esc, mesmo tile); trocar de tile fecha o anterior na hora.
- Ainda não: tooltip no hover, estado real do Modo avião.
- [ ] **Painel lateral recolhe/volta deslizando** com janela maximizada (mouse na borda, tirar o mouse, maximizar/restaurar). Antes ficava seco: o redesenho dele só chegava no fim da animação.
- [ ] Idem com o painel na **borda esquerda** (a do 2º monitor) e o menu abrindo a partir dele: antes sumia seco (deslocamento para a esquerda não era desenhado).

## I8: resize que empurra, Task Land Fluent (2026-12-10)
Conferido por captura do renderer (escuro e claro): quadro esticado e painel aberto. (Até a I8.3 a guia do arrasto só aparecia na CPU.)
- [x] **Resize**: puxar a borda esquerda da Dev para dentro da Task Land: durante o arrasto aparece a grade (contorno de destaque na área nova, a vizinha encolhida em contorno); ao soltar, as duas se reorganizam (vizinha com no mínimo 2 colunas). Encolher a Dev não mexe na Task Land.
- [x] **Win+Shift+G**: redimensionar por cima da vizinha também empurra.
- [x] **Quadro**: colunas ocupam a largura toda e vão até o fim da altura; muitos cartões rolam dentro da coluna; com muitas colunas o quadro rola na horizontal.
- [x] **Hover**: cartão clareia o fundo e o contorno; "+ Nova tarefa" só acende o texto (sem caixa cinza).
- [x] **Painel**: clicar num cartão abre à direita (o cartão fica com contorno de destaque), rola com a roda (também com a descrição em edição); ✕ ou Esc (com um campo aberto) fecha.
- [x] **Topo**: "+ Nova tarefa" centrado no botão; emoji e nome do quadro na mesma linha; título, pesquisa e botão com a mesma altura.
- [x] **Segure para excluir**: a barra vermelha enche enquanto segura; ao completar, a tarefa some e o painel fecha.
- [x] **Resize sem piscar** (CPU): puxar a borda de uma ilha não pisca preto a cada passo.
- [x] **Opções**: aba leve (sem o mini-mapa); rolar e alternar fica liso.
- [x] **Rolagem**: roda do mouse rola suave (Dev, Opções, colunas, painel); sobre o fundo/cabeçalho do quadro (ou coluna sem rolagem) a roda move o quadro na horizontal.
- [x] **Cartões**: contorno na cor da coluna (suave; cheio no hover; aberto = destaque); sem imagem de capa.
- [x] **Fantasma**: arrastar na CPU não deixa rastro (sem sombra).
- [x] **Arrastar cartão/coluna**: a linha de soltar acende no vão sem piscar e sem empurrar os cartões.

## I5: grade, Task Land, MCP, destaque (2026-12-10)
Sua config é migrada na 1ª execução (a Dev, que estava no 2º monitor em `top-left`, vai para `area = [9, 0, 3, 8]` lá, e a Task Land entra no mesmo monitor em `[0, 0, 9, 8]`). Conferido por captura do renderer: quadro com cartões (capa, etiquetas, prioridade, datas, checklist) e página da tarefa (propriedades, checklist, Markdown com imagem). MCP testado por curl (36 ferramentas, tarefa criada pelo MCP aparece e é gravada; Origin/Host estranhos = 403).
- [ ] **Grade**: Dev e Task Land não se sobrepõem; puxar uma borda (qualquer uma que não encoste na borda da tela) e soltar: encaixa na célula mais próxima; por cima da vizinha, ~~recorta~~ empurra (I8).
- [ ] **Win+Shift+G**: tela da grade semitransparente; arrastar uma ilha move, bordas/cantos redimensionam, conflito fica vermelho; Enter salva, Esc cancela.
- ~~**Opções › Layout**: mini-mapa~~ (saiu na I8: a aba fica leve; restam as dicas, I8.3).
- ~~**Task Land / quadro**: visual parecido com o Notion (colunas no mesmo cartão da Dev, pílulas, cartões com sombra), mesmo tema que a Dev no escuro **e no claro**.~~ (substituído na I8: visual Fluent)
- [ ] Criar coluna/tarefa ("+ Nova …", Enter cria e reabre, Esc fecha); "+ Nova" no topo abre a tarefa com o título em edição.
- [ ] Campos no lugar (nova tarefa, nome da coluna/quadro, título do painel): o texto não pula ao começar a editar; "Nova tarefa" aberta parece um cartão comum.
- [ ] **Arrastar** cartão (mesma coluna e entre colunas) e coluna (pelo cabeçalho): linha de destaque no alvo, fantasma sob o cursor; clique simples abre a tarefa.
- [ ] Menu do quadro (⌄): trocar, novo, renomear, ícone, excluir (confirmação no submenu). Filtro e pesquisa.
- [ ] **Painel da tarefa** (era página cheia até a I8): título (clique edita), status no cabeçalho (I8.3), Prioridade/Etiquetas (menus com ✓; "Nova etiqueta…"), Entrega (calendário + atalhos), checklist (marcar, editar, remover no hover), segurar 0,9 s exclui.
- [ ] **Descrição**: clique edita (Markdown), Esc/Concluir renderiza; **Ctrl+V com um print** insere a imagem; links abrem no navegador.
- [ ] Reiniciar: tudo volta igual (`%APPDATA%\frog-devland\tasks\tasks.json`).
- [ ] **MCP**: Opções › MCP mostra "Ouvindo" e o endereço; **Registrar** e depois `claude mcp list` mostra `frog-devland`; pedir ao Claude para criar uma tarefa → aparece na ilha.
- [ ] **Destaque**: com o destaque vermelho, nada fica verde na Dev (WSL ligado, containers rodando, serviços, portas, copiar).
- [ ] RAM em idle com a Task Land aberta (`scripts/measure-idle.ps1`).
