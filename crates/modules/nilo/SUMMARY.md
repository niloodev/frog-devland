# nilo — resumo (ilha Dev)
`module = "nilo"`. Trilho: Geral · Desenvolvimento · Docker · Projetos · Limpeza · ⚙ Opções; painéis de `frog-devland-ui::kit`. Sem `unsafe` (FFI em `frog-devland-win`).

| Item | Forma | Nota |
|---|---|---|
| `Nilo::configure(&cfg, Ctx)` | `Ctx{dir, island, mode, backdrop, renderer}` | o que as Opções precisam fora do `[nilo]`; distro nova é reconfirmada |
| `Tab`, `TAB_COUNT`, `jump_to_tab` | `General/Dev/Docker/Projects/Cleanup/Options` | indicador desliza 220 ms; `jump_to_tab` só no `debug-shot` |
| `Msg` | `Sample/Frame/Tab/…/Measured/Ports/HoldStart(Target)/HoldEnd/Docker/Android/Projects/Dev/Cleanup/Options` | — |
| `hold::Target` | `Wsl/Container/Project/Emulator/Process(pid)/Caches/Prune/Wipe(avd)` | um por vez; segurar 0,9 s; soltar/sair cancela; botões `framed`/`icon`/`wide` |
| `wsl_ready()` / `WSL_READY` | `vmmemWSL` + distro rodando + não desligando | única condição para `wsl -d`/`\\wsl.localhost`; threads de leitura abortam se cair |
| `set_visible` / `set_paused` | flag / `Condvar` | invisível: sem animação, sem vigia do Docker, sem portas |
| `view` / `wanted_height` | sensor → `Measured` | altura = conteúdo (mín. trilho); último painel estica até a base do trilho |
| `Port{port, pid, name}` | ≤ 16, < 49152, sem processos do sistema | `is_wsl_port` (repasse WSL/Docker) não se encerra |

## Threads
| Thread | Quando | Nota |
|---|---|---|
| `devland-nilo` | ilha aberta | 1 s (ADR 0002); processos a cada 2; portas a cada 5 só com Geral à vista (envia só se mudou) |
| `devland-anim` | algo anima, ilha visível | 60 fps (deslize/segurar), 15 fps (barras/esqueleto) |
| `devland-docker` (+`-ev`) | visível e `wsl_ready()` | `ps -a` + `events`; relista após rajada (250 ms, máx. 2 s) |
| `devland-io` / `devland-launch` | curtas | leituras (disco, adb, pastas, versões, Opções, config, tamanhos e ações da Limpeza) / ações (inclui o Claude no WT), toasts, kill |

## Abas
- **Geral**: Sistema (CPU/GPU gráfico; Memória/VRAM barra) + Portas (abrir `localhost`; segurar encerra, só se o exe ainda for o mesmo). As publicadas pelo Docker (invisíveis no Windows com rede `mirrored`) vêm da lista de containers: "nome · Docker", segurar para o container.
- **Desenvolvimento** (sub-abas WSL | Windows, `dev::Sub`):
  - WSL: distro (estado, memória; limite do `.wslconfig`, rede, versão do WSL/kernel via `wsl --version`, que não liga nada, em grade de 2 colunas; botões na largura toda), Disco e Ferramentas em grade de 2 colunas.
  - Disco: `df` na distro × ocupado no Windows (`tools::allocated_size`) numa barra; meta "esparso" se `sparseVhd`. Compactar (largura toda; só erro vira texto):
    - esparso: `wsl -u root --exec fstrim /`, com o WSL pronto, sem admin (o diskpart não compacta esparso);
    - normal: diskpart elevado com o WSL parado; script em `%LOCALAPPDATA%\frog-devland\compact.txt`, fechado e conferido antes do UAC.
  - Windows: Atalhos (MSYS, Terminal, VS Code com `nilo.vscode`), Android Studio (cartão só com estado + Abrir), Emuladores (ligados no meta; AVDs ao abrir; rodando = processos × `%TEMP%\avd\running`; boot por adb TCP, 2 s, só no boot, desiste em 180 s), Ferramentas (versão do recurso do `.exe` no PATH, sem executar) e Variáveis/PATH com copiar.
- **Docker**: `ps -a` (rodando + até 30 parados) por projeto do compose; iniciar/reiniciar/logs (WT); segurar para; projeto: ▷ `compose -p start`, segurar ⏹ `stop`.
- **Projetos**: pastas visíveis (≤ 300 de 5000), sem watcher; branch por `.git/HEAD` (≤ 256 B); Terminal no WSL = `wt new-tab [-p perfil] wsl.exe -d <distro> --cd <pasta>` (o `-d` com `\\wsl.localhost` é ignorado pelo perfil).
- **Limpeza** (lida ao abrir/↻, sem timer): Disco C: (livre/total, cor pelo nível; "Última limpeza" de `%APPDATA%\frog-devland\cleanup.log`, 10 entradas); Caches (shaders da GPU, Temp e CrashDumps só com +1 dia, npm/Yarn/uv/pip; `~\.cache` fica com o Claude); Docker (`system df`, 30 s; segurar = `image prune -f` + `builder prune -f`, só com `wsl_ready()`); Emuladores (tamanho do `.avd`; segurar = wipe: `snapshots\` + `*.qcow2`); Claude Code: prepara `%LOCALAPPDATA%\frog-devland\claude` (skill embutida + `CLAUDE.md`) e roda `/limpeza-pc` numa aba do WT; notas em `%APPDATA%\frog-devland\limpeza\NOTAS.md`; `claude.exe` = `nilo.claude`, PATH local, `~\.local\bin` ou home do MSYS (sem ele: aviso no painel).
- **Opções**: sem texto (a ilha não tem foco de teclado): autostart (HKCU Run), notificações, canto da tela (4 cantos → `anchor`), monitor, altura, distro, perfis do WT, pastas (seletor), tema, renderizador CPU|GPU ("Reinicie para aplicar"), material (só na GPU) → `edit::apply`.
- **Notificações** (`nilo.notify`): container(s) pararam fora da ilha (um aviso por relistagem), emulador pronto, WSL desligou fora da ilha.

## Invariantes
- Trade-off do `docker events`: ADR 0002. Leituras com teto (saídas, linhas, `getprop`, HEAD, `settings.json`); pt-BR ("13,5 / 31,7 GB").
- Argv validado: ID 12–64 hex; projeto `[a-z0-9_-]`; AVD `[A-Za-z0-9._-]`; serial `emulator-N`; título do WT no padrão do Docker; pasta sem `;`, `:` ou controle.
- Skill no binário (`include_str!`): `SKILL.md`/`CLAUDE.md` da pasta de trabalho regravados só se mudarem, sem seguir link; `NOTAS.md` criado uma vez (atômico), nunca sobrescrito; pasta com `settings*.json`/`.mcp.json` é recusada. Limpeza apaga só filhos de pastas fixas (por API), nunca segue junction/symlink e pula o que está em uso; wipe só com o AVD parado, `.avd` dentro da pasta dos AVDs/perfil e sem `*.lock` travado.
