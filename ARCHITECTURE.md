# Frog Devland — arquitetura

Ilhas flutuantes no desktop do Windows (atrás das janelas), no visual do Windows 11. Não mexe na barra do Windows (ADR 0002).

| Meta | Alvo | Medido |
|---|---|---|
| RAM (private) | ≤ 200 MB (ADR 0001) | 25,5 MB na CPU (tiny-skia, padrão) / 183 MB na GPU (wgpu), Dev v4, 2026-12-08 (ADR 0001); **40,6 MB** na CPU com Dev + Task Land (janela ~1900×1360 px) + MCP, 2026-12-10 |
| CPU idle | ~0% fora do tick de 1 s da Dev (portas e processos só com a aba à vista) | 0,05% (v2) |
| Wooglet | o `claude` filho é processo próprio (centenas de MB) e fica **fora** da conta do ADR 0001; só vive com conversa (dorme após 20 min) | a medir |

## Crates
| Crate | Papel |
|---|---|
| `app/frog-devland` | bin: daemon iced (uma janela por ilha × monitor), estilo/posição nas células (`surfaces.rs`), arrasto das bordas e modo layout (`layout.rs`), ferramentas `devland_*` e ponte MCP ↔ UI (`mcp.rs`), hot-reload, log, instância única, `--config <dir>`; feature `debug-shot` (`src/debug.rs`) |
| `frog-devland-win` | **todo** o `unsafe`/FFI: estilo/camada/bordas (`style`), DWM (`dwm`), janela da grade (`overlay`), imagem da área de transferência (`clipboard`), monitores (`monitors`), tema e monitores por evento (`display`), Win+D (`winevents`), amostras do sistema (`sysinfo`), processos (`procs`), serviços (`services`), janelas da barra (`apps`) e bandeja (`tray`), ícones (`appicon`), menu nativo (`menu`), abrir programas (`launch`), registro (`registry`), ferramentas (`tools`: seletor de pasta, PATH, versão do .exe, portas TCP, kill, exe elevado, espaço em disco), toasts (`notify`), `instance`, `system` |
| `frog-devland-config` | `config.toml` (`[[island]]` com `area` na grade 12×8, `[nilo]`, `[mcp]`) e `theme.toml` (`mode`, `backdrop`, `renderer`, `accent`, `tint`), validação, watcher, edição pela UI (`edit`: `toml_edit`, valida antes, uma gravação por vez) |
| `frog-devland-ui` | `Look` (tema + cores do sistema → tokens Fluent), texto, cartão, botões, `meter`, `sparkline`, tokens `raised`/`flyout`/`tone*`, `kit` (trilho, seletor de sub-abas, pesquisa, painéis, linhas, esqueleto, avisos, chips), ícones (Segoe Fluent do sistema) |
| `crates/modules/nilo` | ilha Dev (ver `nilo/SUMMARY.md`) |
| `crates/modules/tasks` | ilha Task Land: quadros kanban no visual Fluent da Dev, tarefa em painel lateral (ver `tasks/SUMMARY.md`) |
| `crates/modules/claude` | ilha Claude Land: limites (status line do Claude Code) e sessões, Windows + WSL (ver `claude/SUMMARY.md`) |
| `crates/claude-status` + bin `app/frog-statusline` | puro: entrada da status line → `status.json`; o bin lê o stdin (≤ 64 KiB), grava (tmp por PID + rename) e imprime a linha; nunca falha alto |
| `crates/modules/swamp` + bin `app/frog-swamp-hook` | ilha Swamp Land: Wooglet (sprite, máquina de estados por prazo) + chat de um `claude -p` headless (ver `swamp/SUMMARY.md`); o bin são os hooks de memória (`session-start`, `pre-compact`): só lê o lar e imprime |
| `frog-devland-mcp` | servidor MCP local (Streamable HTTP em `127.0.0.1`, JSON-RPC; ver `frog-devland-mcp/SUMMARY.md`) |

## Threads
| Thread | Espera em | Quando existe |
|---|---|---|
| UI (iced) | eventos | sempre |
| `devland-exec` | futures (1 thread) | sempre |
| `devland-display` | `GetMessageW` (janela oculta: `WM_HOTKEY` Win+Shift+D e G, `WM_DISPLAYCHANGE`, `WM_SETTINGCHANGE`, tela apagada `GUID_CONSOLE_DISPLAY_STATE`, sessão bloqueada `WTS`) | com alguma ilha |
| `devland-winevents` | `GetMessageW` (hooks de janela; rajadas agrupadas em 150 ms; `Event::Windows` e o hook de títulos só com Processos › Apps à vista) | com alguma ilha |
| `devland-menu` | laço modal do menu | curta (botão direito em Processos › Apps, menus da Task Land, "···" da Claude Land, cabeçalho da Swamp Land) |
| `devland-nilo` | `sleep(1 s)` (exceção documentada, ADR 0002; portas a cada 5 com Geral à vista, processos e serviços a cada 2 com a sub-aba à vista); pausada: `Condvar` | com ilha Dev aberta (pausada se coberta/tela apagada/bloqueada) |
| `devland-watch` (+ thread do notify) | `ReadDirectoryChangesW`; debounce 150 ms, parse ali | sempre |
| `devland-log` | canal | ao 1º log |
| `devland-anim` | `sleep` 16/33 ms | só enquanto algo anima com a ilha visível |
| `devland-swamp-out` | leitura bloqueante do stdout do `claude -p` (linha > 16 MiB descartada sem guardar) | com a sessão do Wooglet aberta |
| `devland-swamp-in` | canal → stdin | idem |
| `devland-swamp-clock` | `recv_timeout` até o próximo prazo (quadro do sapo, barra a cada 250 ms nos primeiros 30 s de uma ação, sono de 20 min); sem prazo, `recv` | com a Swamp Land no layout; oculta, só o prazo do sono |
| `devland-docker` (+ `-ev`) | leitura bloqueante do `docker events` | ilha visível e WSL + distro rodando |
| `devland-io` | — | curta (Task Land: ler/gravar `tasks.json`, imagens e colar; registrar o MCP (`claude mcp add`); janelas, bandeja, ícones e descrições, `kill_all`, disco, adb, pastas, versões, Opções, gravar config, iniciar/parar serviço (UAC do `sc.exe` se negado), `fstrim` do disco esparso, diskpart elevado — espera o UAC; Limpeza: tamanhos, `docker system df`/prune, limpar caches, wipe, preparar a pasta do Claude; Claude Land: índice dos transcripts, `status.json`, plano, `settings.json`, pins, ligar/desligar a status line, `wsl --list --running`; Swamp Land: instalar o lar e a config do app, achar o `claude.exe`, `sessao.json`, Desfazer do "Sempre permitir" (`settings.local.json` do lar)) |
| `devland-mcp` | `accept` bloqueante (`tiny_http`) | com `[mcp] enabled` (padrão); pedidos à UI por canal (teto 10 s) |
| `devland-wait` | `sleep` | Task Land: grava `tasks.json` 400 ms depois da última mudança (uma por rajada); Claude Land: dorme até o reset de cada janela de limite (uma por janela) e tira o aviso de erro após 8 s |
| `devland-claude-watch` (+ thread do notify) | `ReadDirectoryChangesW` (rajada: 700 ms de silêncio, no máx. 2 s) | com a Claude Land: `status.json`, `~/.claude` (settings, credenciais), `projects` (recursivo), `sessions`; pasta criada depois só vale ao reiniciar a ilha |
| `devland-launch` | — | curta (link `http(s)` da descrição de tarefa, terminais, `wsl --shutdown`, `docker stop/start/restart/logs`, `compose -p`, emulador, `adb emu kill`, VS Code, Claude Code (WT; retomar sessão no Windows ou no WSL), Explorer, navegador, toasts, encerrar processo, pasta do lar e links da Swamp Land) |

## Fluxos
- **Ilha**: `reconcile` → `window::open` (oculta) → `style_task`: estilo (`TOOLWINDOW`, `NOACTIVATE`), camada (fundo da ordem Z, pinada pela subclass), células da grade no monitor (`monitors::place_cells`), bordas que redimensionam (`set_resize_edges`), DWM (Mica/Acrylic só na GPU, cantos `Round`, escuro) → mostra.
- **Altura (Dev)**: a ilha preenche as suas células, como as outras. `sensor` → `nilo::Msg::Measured(altura, esticão)`; com a altura da janela (`Nilo::set_size`), o último painel estica até o fim; conteúdo maior rola.
- **Monitores**: `display::Event::Displays` → `reconcile` (abre/fecha cópias de `monitor = "all"`) + reposiciona tudo. Chave de instância = `(id, device)`; o principal é `None`.
- **Tema do Windows**: `display::Event::Theme` (WinRT `UISettings`: cores e "Efeitos de transparência"; enviado ao iniciar e quando muda) → `Look`; `backdrop = "system"` copia a barra (Acrylic com transparência, sólido sem); claro/escuro ou material reaplicam o DWM, destaque só redesenha. Renderizador (`theme.renderer`, padrão CPU/tiny-skia; ADR 0001) vira `ICED_BACKEND` no início do `main` (o herdado é ignorado; `DEVLAND_RENDERER=cpu|gpu` força, para medir); na CPU o material é sempre sólido. GPU: `style::set_erase_black(true)` no boot; na CPU o fundo não é apagado (resize sem piscar).
- **Pausa**: `winevents::Event::Covered` (todas as ilhas inteiramente cobertas por janelas acima delas na ordem Z) ou `display::Event::Screen(false)` (tela apagada/sessão bloqueada) → `nilo::set_paused(true)` + `Nilo::set_visible(false)` (coleta dorme numa `Condvar`, animação e vigia do Docker param; detalhes em `nilo/SUMMARY.md` e `frog-devland-win/SUMMARY.md`). Troca logada.
- **Win+D**: `winevents::Event::Desktop` — desktop em primeiro plano → `Layer::Raised` (acima do desktop, sem topmost); sai → `Layer::Desktop`.
- **Atalho**: `display::Event::Hotkey` (Win+Shift+D) → `Layer::Front` (topmost) + `winevents::set_front(true)`; `winevents::Event::Foreground` (> 400 ms depois) ou o atalho de novo → camada anterior + `set_front(false)` (o vigia reavalia a cobertura: jogo por cima volta a pausar). Ocupado: `HotkeyTaken` → log.
- **Grade**: área de trabalho de cada monitor em 12×8 células (`space.edge` na borda e entre ilhas); `[[island]] area`; ilhas que podem dividir monitor nunca se sobrepõem. Config antiga migrada uma vez no boot (`frog-devland-config/SUMMARY.md`).
- **Bordas**: as que não encostam na borda da grade redimensionam (6 px, cantos também). `WM_NCLBUTTONDOWN` **não vai ao Windows**: o laço modal dele deixa o iced parado até soltar. `style::on_edge_press` → `layout::edge_press` abre a janela da grade (`overlay::start_drag`), que captura o mouse; passou de 3 px, desenha a grade e o destino. As ilhas ficam paradas. A prévia já empurra as vizinhas (`grid::push`); soltar → `Msg::Areas` → `set_areas` (reposiciona já e grava `Change::Areas`). Esc, botão direito ou perder o mouse cancela. Tudo no wndproc, com o retrato `layout::World` (refeito por `sync_layout`).
- **Ilha dispensada antes de nascer**: o iced ignora `close` de janela ainda não criada; `Msg::Opened` fecha a que não é mais esperada.
- **Modo layout** (Win+Shift+G): a mesma janela da grade, uma por monitor e com teclado (`overlay::start_editor`), e o mesmo `layout::Editor`: arrastar move, bordas e cantos redimensionam; Enter/Salvar grava tudo, Esc cancela (no meio de um arrasto, só ele).
- **Opções**: `edit::apply` (fora da UI) → watcher → `reconcile`, como edição à mão.
- **Hot-reload**: watcher → parse/validação fora da UI → `reconcile`; inválida mantém a anterior e loga.
- **Dev**: amostra 1 s → `Msg::Sample`; Docker por eventos; Android, Projetos e Limpeza sob demanda; ações destrutivas = segurar 0,9 s (apagar arquivos: só a aba Limpeza; regras em `nilo/SUMMARY.md`). Detalhes em `crates/modules/nilo/SUMMARY.md`.
- **Teclado**: campo de texto aberto (Dev: pesquisa; Task Land: qualquer campo) → `keyboard_wanted()` do módulo → app `style::set_keyboard(true)` só nas janelas daquele módulo (tira `NOACTIVATE`, ativa a ilha sob o cursor, senão a 1ª) e assina `Unfocused`; Esc, Enter, clicar fora ou ilha coberta → `set_keyboard(false)`. Fora disso a ilha nunca pega o foco.
- **Task Land**: store em memória na UI (dona); toda mudança é `tasks::store::Op` (UI e MCP); `tasks.json` gravado em `devland-io` (tmp + rename) 400 ms após a última mudança; imagens (Ctrl+V na descrição → `clipboard::image` → PNG) em `tasks\img`, decodificadas só as da tarefa aberta (painel); cartões sem capa. Detalhes em `crates/modules/tasks/SUMMARY.md`.
- **Claude Land**: `frog-statusline.exe` (status line do Claude Code no Windows e no WSL, ligada pela ilha com confirmação) grava `status.json` → vigia → ilha; toasts em 80/95% e no reset (despertador). Transcripts → índice incremental em `devland-io`, só com a ilha visível: varredura completa no início (Windows, depois WSL); depois só os `.jsonl` que o vigia apontou e, do WSL (não vigiado), o `transcript_path` que a status line de lá manda. WSL só com a distro rodando (consultada antes de cada acesso). Detalhes em `crates/modules/claude/SUMMARY.md`.
- **Swamp Land**: `configure` instala o lar (`%USERPROFILE%\swamp`: memória, skills, `CLAUDE.md`) e a config do app (`%LOCALAPPDATA%\frog-devland\swamp`: `settings.json`, `persona.md`, `mcp.json`, sempre regravados) em `devland-io` → a 1ª mensagem sobe o `claude -p` (stream-json, `--permission-prompt-tool stdio`, `--settings`/`--mcp-config`/`--append-system-prompt-file` da pasta do app, `--permission-mode` explícito, `--resume` da sessão do dia, sem `ANTHROPIC_API_KEY`, num job próprio) → eventos (deltas juntados por lote) viram chat (`chat`) e atividade do sapo (`mascot`). Aprovação, pergunta e plano: `can_use_tool` → cartão → `control_response`. Mensagem com turno em andamento fica na fila da ilha e sai junta no fim do turno. 20 min sem conversa: `/diario` (com ≥ 3 turnos) e o processo fecha. Limpeza › "Pedir ao Wooglet" = `nilo::Msg::AskWooglet` → `Swamp::ask`. Detalhes em `crates/modules/swamp/SUMMARY.md`.
- **MCP**: `Subscription::run_with(port, mcp::events)` sobe o servidor (`devland-mcp`); `devland_*` leem o sistema na própria thread (processos, serviços, janelas, portas, disco) ou pedem à UI o que ela já tem (`Nilo::mcp_snapshot`, `devland_get_layout`); `tasks_*` vão à UI (`Msg::Mcp`), que aplica a `Op`, grava e redesenha. Porta/ligado mudaram → a assinatura troca e o servidor antigo cai. ADR 0003.

## Invariantes
- Sem polling, exceto o tick da Dev (ADR 0002); a Swamp Land usa prazos (ADR 0004). Nada de I/O na thread de UI (config, log, ações: threads/watcher).
- Caminhos de programas por API (`GetSystemWindowsDirectoryW`, Known Folders: `LocalAppData`, `RoamingAppData`, perfil), nunca por variável de ambiente; nunca `cmd /c`.
- Com o WSL (ou a distro) desligado, nada chama `wsl -d` nem toca `\\wsl.localhost` (não religa). WSL = só `vmmemWSL` (`vmmem` pode ser outra VM).
- Processo filho longo (`docker events`, `claude -p` do Wooglet) só enquanto vale a condição; morto no `Drop`. O `claude -p` fica num job `KILL_ON_JOB_CLOSE` próprio: soltar a sessão (ou o app cair) encerra a árvore inteira (comandos longos, servidores MCP).
- Dados do Android seguem as variáveis do SDK (`ANDROID_AVD_HOME`, `ANDROID_USER_HOME`; só caminho local) e `%TEMP%`; programas, nunca.
- Config só é gravada por `edit::apply`. Fora dela, o app só grava em `%APPDATA%\frog-devland` / `%LOCALAPPDATA%\frog-devland` (log, estado, `cleanup.log`, pasta do Claude; exceção: a chave `statusLine` da Claude Land, abaixo); `limpeza\NOTAS.md` é do usuário e nunca é sobrescrito. Tudo o que o app usa vem do repo (a skill da limpeza vai embutida e o lar do Wooglet). Registro: só HKCU (Run, AppUserModelId). UAC só para compactar o disco não esparso do WSL, com ele parado (esparso: `fstrim` sem admin), e para iniciar/parar serviço negado ao usuário (`sc.exe`).
- PATH só serve para achar o `.exe` e ler a versão do recurso; nada é executado por ele.
- `nvml.dll` só de System32.
- MCP só em loopback, sem token; nenhuma ferramenta muda o sistema (encerrar, parar, limpar ficam só na UI com "segurar"). ADR 0003.
- Task Land só grava em `%APPDATA%\frog-devland\tasks` (`tasks.json`, `img\`); imagem só com nome `[0-9a-f]{1,32}.png`, sem seguir link.
- Claude Land só grava em `%APPDATA%\frog-devland\claude` (`status.json`, `alerts.json`, `pins.json`), `%LOCALAPPDATA%\frog-devland\claude-land` (índice, backups) e, com confirmação, na chave `statusLine` do `settings.json` do Claude Code no Windows e, com a distro rodando, no do usuário padrão do WSL; nunca lê o token OAuth (do `.credentials.json` só `subscriptionType`/`rateLimitTier`).
- Swamp Land só grava no lar `%USERPROFILE%\swamp` (só numa pasta vazia ou já do Wooglet: marcador `.wooglet\lar.json`; gerenciado editado pelo usuário → `.novo`; memória só se faltar; sem seguir link) e em `%LOCALAPPDATA%\frog-devland\swamp` (config do app, `sessao.json`). A config que o modelo poderia usar para se dar permissão (hooks, regras, MCP, persona) fica **fora do cwd**, é sempre regravada e tem `deny` de edição. Nada é aprovado sozinho; nunca `bypassPermissions`; o "Sempre permitir" só grava `addRules` no projeto ou na sessão e nunca para comando perigoso (nem prefixo aberto como `wsl:*`), e o Desfazer só tira as regras exatas de `permissions.allow` em `<lar>\.claude\settings.local.json`; antes de cada sessão, o `.claude` do lar só pode ter permissões; pré-aprovado só `devland_get/list*` e `tasks_get/list*`. Sai do ambiente do filho: `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_BASE_URL`, `CLAUDECODE`, `CLAUDE_CODE_ENTRYPOINT`.
- Captura do renderer (`debug-shot`) não existe no build normal.
