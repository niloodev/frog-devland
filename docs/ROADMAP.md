# Roadmap

Escopo atual: ilhas flutuantes no desktop, visual Windows 11 (ADR 0002). M0–M5c (substituir a barra) foram encerrados e o código removido; histórico em `docs/VALIDAR.md` e no ADR 0002. Cada etapa termina com o workflow dos 5 agentes (`CLAUDE.md`).

| # | Entrega | Critério | Status |
|---|---|---|---|
| I0 | Remover barra/dock/fail-safe/módulos de status | compila, testes verdes, barra do Windows intocada | ✅ |
| I1 | Tema Windows 11: claro/escuro e destaque do sistema ao vivo, Mica/Acrylic, Segoe UI Variable, ícones Segoe Fluent | trocar o tema do Windows muda a ilha sem reiniciar | ✅ (validar) |
| I2 | Multi-monitor: `monitor = "primary" \| "all"`, reage a conectar/desconectar | cópia aparece/some com o monitor | ✅ (validar) |
| I3 | Ilha Dev: WSL (status, RAM, Terminal, desligar segurando 0,9 s), CPU/RAM/GPU/VRAM com gráficos | dados batem com o Gerenciador de Tarefas | ✅ |
| I4 | Dev v2: abas Geral/Docker/Android/Projetos; MSYS; containers (parar segurando), emuladores (ligar/desligar), Android Studio, pastas Windows/WSL (VS Code, Terminal, Explorer) | containers/emuladores/pastas batem com `docker ps`, Device Manager e Explorer; WSL desligado nunca é religado sozinho | ✅ (validar) |
| I4.1 | Dev v3: trilho lateral, densidade compacta, altura pelo conteúdo | nada pula ao trocar de aba ou ao carregar; rola acima de `size[1]` | ✅ (validar) |
| I4.2 | Dev v4: Geral (Sistema + Portas), Desenvolvimento (WSL + Windows·MSYS, disco e compactar), Docker (todos, iniciar/reiniciar/logs, compose), Projetos (branch; Terminal no WSL já na pasta), Opções (⚙), Win+Shift+D, largura pela borda, notificações | Opções gravam e o hot-reload aplica; portas/versões batem com `netstat -ano` / `--version` | ✅ (validar) |
| I4.3 | Desenvolvimento com sub-abas WSL | Windows; Android dentro de Windows; disco (arquivo × em uso); compactar consertado (esparso via `fstrim`); ⚙ junto do trilho; ferramentas e infos do WSL em grade | Compactar reduz o ocupado no Windows; nada some do que existia | ✅ (validar) |
| I4.4 | Aba Limpeza: Disco C: + histórico, caches da skill `limpeza-pc`, Docker (imagens soltas + cache de build), wipe de emulador, Claude Code com a skill `limpeza-pc` embutida (pasta própria + `NOTAS.md` da máquina) | tamanhos batem com o Explorer; segurar limpa e o livre do C: sobe | ✅ (validar) |
| I4.5 | Passada de RAM: renderizador CPU (tiny-skia) como padrão, GPU opcional em Opções; Android em 2 cartões; Projetos sem Recentes | ≤ 30 MB privados em idle (medido 25,5 vs 183 MB no wgpu; ADR 0001) | ✅ (validado: renderizador) |
| I4.6 | Aba Processos: Apps (janelas + bandeja; menu nativo), Processos (todos, CPU/Memória, segurar encerra), Serviços (▷ / segurar, UAC se preciso), pesquisa com teclado só enquanto digita; seletor de sub-abas padronizado (`docs/DESIGN.md`) | números batem com o Gerenciador de Tarefas; listas por evento ou só com a sub-aba à vista | ✅ (validar) |
| I5.1 | Grade 12×8: `area` por ilha, sem sobreposição, migração da config antiga; bordas encaixam; modo layout (Win+Shift+G); mapa nas Opções | arrastar/redimensionar encaixa e nunca sobrepõe; config antiga vira `area` | ✅ (validar) |
| I5.2 | Task Land (`module = "tasks"`): quadros, colunas e tarefas reordenáveis (arrastar), Markdown renderizado (clique edita), imagens por Ctrl+V, etiquetas, prioridade, entrega, checklist (visual trocado pelo Fluent na I8.2) | criar/mover/editar persiste ao reiniciar; RAM ≤ 30 MB na CPU | ◐ funciona (validar); RAM medida 40,6 MB com as duas ilhas (o framebuffer da janela grande pesa ~10 MB) |
| I5.3 | Servidor MCP local (`devland_*` leitura, `tasks_*` leitura/escrita), registro no Claude Code pelas Opções; skill global `/tarefas` (`crates/modules/tasks/assets`); ADR 0003 | `tools/list`/`tools/call` pelo Claude Code; Origin/Host estranhos → 403 | ✅ (validar) |
| I5.4 | Destaque padronizado: estado ativo usa a cor de destaque (sem verde fixo) | com destaque vermelho, nada fica verde na Dev | ✅ (validar) |
| I8.1 | Resize empurra a vizinha (`grid::push`, mín. 2 células) nas bordas e no modo layout; guia da grade durante o arrasto (cor-chave, CPU) | puxar a borda da Dev para dentro da Task Land encolhe a Task Land | ✅ (validar) |
| I8.2 | Task Land no visual Fluent da Dev: colunas dividem a largura e rolam sozinhas, cartões com hover, links "+ …" sem caixa, tarefa em painel lateral | ilha esticada sem espaço vazio; painel rola | ✅ (validar) |
| I8.3 | Arrasto de borda e modo layout numa janela nativa da grade (sem o laço modal do Windows); Dev preenche as células; hierarquia visual (concluídas discretas, cliente em legenda, ativos primeiro); descrição de tarefa não vai mais para outra | a grade aparece com o botão apertado e a ilha cai no lugar mostrado | ✅ (validar) |
| I9 | Claude Land (`module = "claude"`): limites da sessão de 5 h e da semana pela status line do Claude Code (`frog-statusline.exe`, ligada pela ilha com confirmação), avisos em 80/95% e no reset, sessões fixáveis com "Retomar" (Windows e WSL), sem as do lar do Wooglet; a aba Uso (tokens por dia e projeto) saiu em 2026-12-17 | % batem com o `/usage` do Claude Code; sessões e projetos batem com os transcripts | ✅ (validar) |
| I10 | Swamp Land (`module = "swamp"`): Wooglet (pixel, 13 humores, carinho, reações no meio da conversa, animação por prazo; ADR 0004) + chat de um `claude -p` headless no lar do Wooglet (`app::swamp_home`): aprovar/negar (perigoso = segurar), "Sempre permitir" com a regra à vista, pergunta (radio, 1–9), plano, modos Padrão/Aceitar edições/Plano/Auto (Shift+Tab), modelo, fila com "Tirar", interromper, `/` comandos, memória (diário como triagem + `frog-swamp-hook`; conversas efêmeras); Limpeza › "Pedir ao Wooglet" | o chat faz o que o Claude Code faz para aprovar e planejar; nada roda em ocioso; a árvore do processo morre com a sessão e com o app | ◐ (validar); falta: anexos e `@`, contexto %, esforço no modelo, "Tentar agora" na API cheia, "Desfazer N arquivos editados" (⋯) |
| I6 | Autostart (HKCU Run), na aba Opções | aparece em Configurações › Apps › Inicialização | ✅ (validar) |
| I7 | Menu de opções para customizar as ilhas (monitor etc.); corrigir `monitor = "all"`: o estado é um só (o "segurar" e a aba mudam em todas as cópias) | pedido do usuário | ◐ menu feito (I4.2); falta o estado por cópia em `all` |

## v1.0.0: qualquer PC de dev (plano: tarefa #194 da Task Land)
| # | Entrega | Critério | Status |
|---|---|---|---|
| E0 | Instâncias isoladas (`--instance`, `run-dev.ps1`, `guard.ps1`; ADR 0005); 5º revisor (`portability-reviewer`) | a `dev` roda ao lado da instalada e o `guard.ps1` não acusa nada | ✅ |
| E1 | Dados fixos (`DEVLAND_FIXTURE`, feature `fixture` dos módulos), roteiro de capturas por módulo, `scripts/visual-check.ps1` + `tools/visual-diff`; linha de base da v0.7.2 (88 capturas, claro/escuro) | duas capturas seguidas dão 0 px de diferença | ✅ |
| E2 | Config v2 (`[dev]`, `language`, `setup`, `[agents]`, `[swamp]`, chave desconhecida = aviso), migração com backup, crate `frog-devland-i18n` (ADR 0006) | a config de quem usa a 0.7.2 migra sem perder nada; visual idêntico | ✅ |
| E3 | Textos de todas as ilhas e do modo layout em pt-BR + inglês (`t!` lado a lado; datas e números pelo idioma; ADR 0006) | capturas em pt-BR idênticas à base; `en` e `pseudo` capturados | ✅ |
| E4 | Detecção do ambiente (crate `frog-devland-env`: distros pelo registro, Docker, WT, shells, VS Code, Claude Code, Codex) | sem ligar o WSL; regras puras testadas | ✅ |
| E5 | Ilha Dev adaptável (WSL opcional e WSL1, Docker no Windows ou no WSL, terminal WT ou console, atalhos conforme a máquina, pasta WSL por UNC, mesma pasta uma vez) | cenários `no-wsl`, `docker-win`, `no-docker`, `no-wt` capturados; `base` igual fora das Opções | ✅ |
| E6 | Camada de agentes (`crates/agents`; ADR 0007): MCP e `/tarefas` no Claude Code e no Codex, token do MCP, ponte `frog-mcp-bridge` para o WSL (registrada pelo assistente desde a v1.3) | `tools/list` pela ponte com token; sem token = 401 | ✅ |
| E7 | Aviso de versão nova (opt-in, WinHTTP), Reparar / Remover integrações, Exportar diagnóstico anonimizado | diagnóstico sem usuário nem caminhos (teste) | ✅ |
| E8 | Janela de configuração (`crates/modules/setup`): assistente da 1ª execução e "Revisar configuração" | abre sozinha sem config; "Aplicar" grava tudo numa edição | ✅ |
| E9 | Agent Land: sessões e limites do Codex (rollouts), "Retomar" do Codex | fixture com sessões dos dois agentes | ✅ |
| E10 | Wooglet: o cérebro atrás de `Brain` (só o Claude Code; Codex adiado, ver v1.3), lar escolhido (`[swamp] home`, dentro da pasta do usuário) | comportamento igual | ✅ |
| E11–E13 | Inglês revisado, vestígios do PC do autor (distro vazia = padrão), docs, versão 1.0.0, QA por cenário | `docs/VALIDAR.md` (Windows Sandbox fica com o usuário) | 🟡 |

## v1.3 (tarefa F-16 da Task Land)
| # | Entrega | Critério | Status |
|---|---|---|---|
| 1 | Pontas soltas da v1.0: Ctrl+clique nos links do Wooglet, sessões do Codex no WSL, ponte do MCP registrada na distro, capturas estáveis | nada liga o WSL sozinho | 🟡 feito; falta validar |
| 2 | Persona, skills e MCP em inglês | app em inglês = tudo o que vai ao modelo em inglês; pt-BR igual | 🟡 feito; falta validar |
| 3 | Podman/Rancher, Cygwin, JetBrains Toolbox, VS Code Insiders; caches de pacotes (npm/Yarn/uv/pip, pnpm, Gradle, NuGet e cargo) | o que não existe na máquina não aparece; Podman, Rancher, Cygwin e JetBrains só por teste puro e cenário `podman` | ✅ (validar) |
| 4 | Copilot CLI, Antigravity e opencode na camada de agentes | MCP, sessões e retomada do que cada um oferecer | 🟡 feito e testado com os CLIs de verdade, sem login (Antigravity sem sessões: a lista pede login); falta validar |
| 5 | Codex como cérebro do Wooglet (spike do `codex app-server` antes) | aprovação, `deny` e memória protegida como no Claude; senão para no spike | ⏸ fora da 1.3: spike feito (`swamp/SPIKE-CODEX.md`), regras ok com configuração estrita; os termos do login não dizem se um app novo pode usá-lo |
| 6 | winget (ARM64 fica para depois) | atualizar pelo winget não quebra status line, autostart nem MCP | ◐ manifesto pronto (`scripts/winget-manifest.ps1`); depois da release: teste local de instalar e o PR no `winget-pkgs`; atualizar, só na versão seguinte |
| 7 | Atualização pelo app, com assinatura própria do projeto (ADR 0008) | baixa, confere e pede ok; versão que não abre volta sozinha; nada entra sem assinatura | ◐ chave gerada; falta a 1ª troca real (a versão seguinte à 1.3.0) |

## v1.4 (tarefa F-63 da Task Land)
| # | Entrega | Critério | Status |
|---|---|---|---|
| 1 | O chat do Wooglet não trava mais depois do sono | dormir sempre libera a conversa; voltar durante o diário cancela o sono | 🟡 feito; falta validar |
| 2 | Renomear sessões na Agent Land (lápis na linha; o nome vai ao Claude Code ao retomar) | o nome sobrevive a reiniciar o app; vale o mais recente entre o da ilha e o `/rename` do terminal | 🟡 feito; falta validar |
