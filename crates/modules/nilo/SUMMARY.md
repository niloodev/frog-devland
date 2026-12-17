# nilo — resumo (ilha Dev)
`module = "nilo"`. Trilho: Geral · Desenvolvimento · Projetos · Docker · Processos · Limpeza · ⚙ Opções; painéis de `frog-devland-ui::kit`. Sem `unsafe` (FFI em `frog-devland-win`). `mcp_snapshot(seção)` = o que já está em memória, em JSON, para o MCP.

| Item | Forma | Nota |
|---|---|---|
| `Nilo::configure(&cfg, Ctx)` | `Ctx{dir, island, islands, mcp, mode, backdrop, renderer}` | o que as Opções precisam fora do `[nilo]`; distro nova é reconfirmada |
| `Tab`, `TAB_COUNT`, `jump_to_tab` | `General/Dev/Docker/Projects/Cleanup/Processes/Options` | indicador desliza 220 ms; `jump_to_tab` só no `debug-shot` |
| `Msg` | `Sample/Frame/Tab/…/Measured/Ports/HoldStart(Target)/HoldEnd/Docker/Android/Projects/Dev/Cleanup/Procs/Options` | `windows_changed()` (o app repassa `winevents::Event::Windows`); `keyboard_wanted()` / `keyboard_lost()` (teclado só na pesquisa; ver ARCHITECTURE) |
| `hold::Target` | `Wsl/Container/Project/Emulator/Process(pid)/Caches/Prune/Wipe(avd)/Group(exe)` | um por vez; segurar 0,9 s; soltar/sair cancela; botões `framed`/`icon`/`wide` |
| `wsl_ready()` / `WSL_READY` | `vmmemWSL` + distro rodando + não desligando | única condição para `wsl -d`/`\\wsl.localhost`; threads de leitura abortam se cair |
| `set_visible` / `set_paused` | flag / `Condvar` | invisível: sem animação, sem vigia do Docker, sem portas, sem processos nem janelas |
| `view` / `set_size(largura, altura)` | sensor → `Measured` | a ilha preenche as células; último painel estica até o fim (no mínimo, a base do trilho); conteúdo maior rola; em vários monitores (`set_copies`) não estica |
| `Port{port, pid, name}` | ≤ 16, < 49152, sem processos do sistema | `is_wsl_port` (repasse WSL/Docker) não se encerra |

## Threads
| Thread | Quando | Nota |
|---|---|---|
| `devland-nilo` | ilha aberta | 1 s (ADR 0002); snapshot WSL/Android a cada 2; processos e serviços a cada 2 só com a sub-aba à vista (1ª leitura na hora; amostrador solto ao sair); portas a cada 5 só com Geral à vista (envia só se mudou) |
| `devland-anim` | algo anima, ilha visível | 60 fps (deslize/segurar), 15 fps (barras/esqueleto) |
| `devland-docker` (+`-ev`) | visível e `wsl_ready()` | `ps -a` + `events`; relista após rajada (250 ms, máx. 2 s) |
| `devland-io` / `devland-launch` / `devland-menu` | curtas | leituras (disco, adb, pastas, versões, Opções, config, Limpeza, janelas, ícones/descrições, `kill_all`) / ações (Claude no WT, janelas, abrir local), toasts, kill / menu nativo (laço modal, um por vez) |

## Abas
- **Geral**: Sistema (CPU/GPU gráfico; Memória/VRAM barra) + Portas (abrir `localhost`; segurar encerra, só se o exe ainda for o mesmo). As publicadas pelo Docker (invisíveis no Windows com rede `mirrored`) vêm da lista de containers: "nome · Docker", segurar para o container.
- **Desenvolvimento** (sub-abas WSL | Windows, `dev::Sub`):
  - WSL: distro (estado; memória em uso × limite do `.wslconfig` em barra, ou só o uso sem limite legível; rede, versão do WSL/kernel via `wsl --version`, que não liga nada, em grade de 2 colunas; botões na largura toda), Disco e Ferramentas em grade de 2 colunas.
  - Disco: `df` na distro × ocupado no Windows (`tools::allocated_size`) numa barra; meta "esparso" se `sparseVhd`. Compactar (largura toda; só erro vira texto):
    - esparso: `wsl -u root --exec fstrim /`, com o WSL pronto, sem admin (o diskpart não compacta esparso);
    - normal: diskpart elevado com o WSL parado; script em `%LOCALAPPDATA%\frog-devland\compact.txt`, fechado e conferido antes do UAC.
  - Windows: Atalhos (MSYS, Terminal, VS Code com `nilo.vscode`), Android Studio (cartão só com estado + Abrir), Emuladores (ligados no meta; AVDs ao abrir; rodando = processos × `%TEMP%\avd\running`; boot por adb TCP, 2 s, só no boot, desiste em 180 s), Ferramentas (versão do recurso do `.exe` no PATH, sem executar) e Variáveis/PATH com copiar.
- **Docker**: `ps -a` (rodando + até 30 parados) por projeto do compose (os com algo rodando primeiro); iniciar/reiniciar/logs (WT); segurar para; projeto: ▷ `compose -p start`, segurar ⏹ `stop`.
- **Projetos**: pastas visíveis (≤ 300 de 5000), sem watcher; branch por `.git/HEAD` (≤ 256 B); Terminal no WSL = `wt new-tab [-p perfil] wsl.exe -d <distro> --cd <pasta>` (o `-d` com `\\wsl.localhost` é ignorado pelo perfil).
- **Limpeza** (lida ao abrir/↻, sem timer): Disco C: (livre/total, cor pelo nível; "Última limpeza" de `%APPDATA%\frog-devland\cleanup.log`, 10 entradas); Caches (shaders da GPU, Temp e CrashDumps só com +1 dia, npm/Yarn/uv/pip; `~\.cache` fica com o Claude); Docker (`system df`, 30 s; segurar = `image prune -f` + `builder prune -f`, só com `wsl_ready()`); Emuladores (tamanho do `.avd`; segurar = wipe: `snapshots\` + `*.qcow2`); Claude Code: prepara `%LOCALAPPDATA%\frog-devland\claude` (skill embutida + `CLAUDE.md`) e roda `/limpeza-pc` numa aba do WT; notas em `%APPDATA%\frog-devland\limpeza\NOTAS.md`; `claude.exe` = `nilo.claude`, PATH local, `~\.local\bin` ou home do MSYS (sem ele: aviso no painel).
- **Processos** (sub-abas Apps | Processos | Serviços, `procs::Sub`): Apps = cartão Janelas (barra, por evento, ordem estável; clique = frente) + cartão Bandeja (`tray::running` sem os `.exe` com janela; clique = abrir o `.exe`); botão direito = menu nativo (ações de janela/processo; empacotados só encerram). Processos = todos, agrupados por `.exe` (nome = `FileDescription`), colunas CPU | Memória clicáveis, barrinha da ordenada; segurar ⏹ encerra o grupo. Serviços = em execução primeiro; ▷ inicia, segurar ⏹ para; negado = `sc.exe` elevado (UAC). Pesquisa em Processos e Serviços (uma cada). Erros = aviso por 5 s. Ícones/descrições em `devland-io`, só à vista.
- **Opções**: sem campos de texto: autostart (HKCU Run), notificações, monitor, **Layout** (só as dicas: borda redimensiona, Win+Shift+G move, Win+Shift+D traz para a frente), **MCP** (liga/desliga, endereço com copiar, "Registrar" no Claude Code (ADR 0003; `claude.exe` procurado ao abrir a aba, como na Limpeza)), distro, perfis do WT, pastas (seletor), tema, renderizador CPU|GPU ("Reinicie para aplicar"), material (só na GPU) → `edit::apply`. Notificações (`nilo.notify`): container(s) pararam fora da ilha (um aviso por relistagem), emulador pronto, WSL desligou fora da ilha; também os avisos da Claude Land.
- **Usado pela Claude Land** (bloqueiam: fora da UI): `claude_exe(cfg)`, `distro_running_checked(d)`, `wsl_home(d)` (`printenv HOME`, só com a distro rodando), `claude_resume(exe, pasta, id, título)`, `claude_resume_wsl(perfil, distro, pasta, id)`; `kit::action` (botão compacto) foi para o `frog-devland-ui`.

## Invariantes
- Estado ativo usa o destaque (`l.accent`), nunca verde fixo (`docs/DESIGN.md`). Trade-off do `docker events`: ADR 0002. Leituras com teto (saídas, linhas, `getprop`, HEAD, `settings.json`); pt-BR ("13,5 / 31,7 GB"). Argv validado: ID 12–64 hex; projeto `[a-z0-9_-]`; AVD `[A-Za-z0-9._-]`; serial `emulator-N`; título do WT no padrão do Docker (sessão do Claude: sem `;` nem `-` no início); pasta sem `;`, `:` ou controle; sessão do Claude 8–64 `[0-9a-f-]`, sem `-` no início.
- Skill no binário (`include_str!`): `SKILL.md`/`CLAUDE.md` da pasta de trabalho regravados só se mudarem, sem seguir link; `NOTAS.md` criado uma vez (atômico), nunca sobrescrito; pasta com `settings*.json`/`.mcp.json` é recusada. Limpeza apaga só filhos de pastas fixas (por API), nunca segue junction/symlink e pula o que está em uso; wipe só com o AVD parado, `.avd` dentro da pasta dos AVDs/perfil e sem `*.lock` travado.
- Processos: críticos (lista + `IsProcessCritical` no `tools::kill`) e o próprio nunca se encerram, conferido de novo no fim do segurar; `kill_all` confere o nome PID a PID; ações de janela revalidam HWND + PID; ícone/descrição só de `.exe` local (nada em `\\servidor`).
