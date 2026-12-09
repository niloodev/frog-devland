# Frog Devland — arquitetura

Ilhas flutuantes no desktop do Windows (atrás das janelas), no visual do Windows 11. Não mexe na barra do Windows (ADR 0002).

| Meta | Alvo | Medido |
|---|---|---|
| RAM (private) | ≤ 200 MB (ADR 0001) | 25,5 MB na CPU (tiny-skia, padrão) / 183 MB na GPU (wgpu), Dev v4, 2026-12-08 (ADR 0001) |
| CPU idle | ~0% fora do tick de 1 s da Dev (portas e processos só com a aba à vista) | 0,05% (v2) |

## Crates
| Crate | Papel |
|---|---|
| `app/frog-devland` | bin: daemon iced (uma janela por ilha × monitor), estilo/posição (`surfaces.rs`), hot-reload, log, instância única, `--config <dir>`; feature `debug-shot` (`src/debug.rs`) |
| `frog-devland-win` | **todo** o `unsafe`/FFI: estilo/camada (`style`), DWM (`dwm`), monitores (`monitors`), tema e monitores por evento (`display`), Win+D (`winevents`), amostras do sistema (`sysinfo`), processos (`procs`), serviços (`services`), janelas da barra (`apps`) e bandeja (`tray`), ícones (`appicon`), menu nativo (`menu`), abrir programas (`launch`), registro (`registry`), ferramentas (`tools`: seletor de pasta, PATH, versão do .exe, portas TCP, kill, exe elevado, espaço em disco), toasts (`notify`), `instance`, `system` |
| `frog-devland-config` | `config.toml` (`[[island]]`, `[nilo]`) e `theme.toml` (`mode`, `backdrop`, `renderer`, `accent`, `tint`), validação, watcher, edição pela UI (`edit`: `toml_edit`, valida antes, uma gravação por vez) |
| `frog-devland-ui` | `Look` (tema + cores do sistema → tokens Fluent), texto, cartão, botões, `meter`, `sparkline`, `kit` (trilho, seletor de sub-abas, pesquisa, painéis, linhas, esqueleto, avisos, chips), ícones (Segoe Fluent do sistema) |
| `crates/modules/nilo` | ilha Dev (ver `nilo/SUMMARY.md`) |

## Threads
| Thread | Espera em | Quando existe |
|---|---|---|
| UI (iced) | eventos | sempre |
| `devland-exec` | futures (1 thread) | sempre |
| `devland-display` | `GetMessageW` (janela oculta: `WM_DISPLAYCHANGE`, `WM_SETTINGCHANGE`, tela apagada `GUID_CONSOLE_DISPLAY_STATE`, sessão bloqueada `WTS`) | com alguma ilha |
| `devland-winevents` | `GetMessageW` (hooks de janela; rajadas agrupadas em 150 ms; `Event::Windows` e o hook de títulos só com Processos › Apps à vista) | com alguma ilha |
| `devland-menu` | laço modal do menu | curta (botão direito em Processos › Apps) |
| `devland-nilo` | `sleep(1 s)` (exceção documentada, ADR 0002; portas a cada 5 com Geral à vista, processos e serviços a cada 2 com a sub-aba à vista); pausada: `Condvar` | com ilha Dev aberta (pausada se coberta/tela apagada/bloqueada) |
| `devland-watch` (+ thread do notify) | `ReadDirectoryChangesW`; debounce 150 ms, parse ali | sempre |
| `devland-log` | canal | ao 1º log |
| `devland-anim` | `sleep` 16/33 ms | só enquanto algo anima com a ilha visível |
| `devland-docker` (+ `-ev`) | leitura bloqueante do `docker events` | ilha visível e WSL + distro rodando |
| `devland-io` | — | curta (janelas, bandeja, ícones e descrições, `kill_all`, disco, adb, pastas, versões, Opções, gravar config, iniciar/parar serviço (UAC do `sc.exe` se negado), `fstrim` do disco esparso, diskpart elevado — espera o UAC; Limpeza: tamanhos, `docker system df`/prune, limpar caches, wipe, preparar a pasta do Claude) |
| `devland-width` | `sleep` (uma por arrasto) | ao puxar a borda: grava só a última largura |
| `devland-launch` | — | curta (terminais, `wsl --shutdown`, `docker stop/start/restart/logs`, `compose -p`, emulador, `adb emu kill`, VS Code, Claude Code (WT), Explorer, navegador, toasts, encerrar processo) |

## Fluxos
- **Ilha**: `reconcile` → `window::open` (oculta) → `style_task`: estilo (`TOOLWINDOW`, `NOACTIVATE`), camada (fundo da ordem Z, pinada pela subclass), posição na área de trabalho do monitor (`monitors::place`), DWM (Mica/Acrylic só na GPU, cantos `Round`, escuro) → mostra.
- **Altura (Dev)**: `sensor` → `nilo::Msg::Measured` → `Nilo::wanted_height` → `fit_dev` → `surfaces::fit_height` (+2×`WIN_PAD`, mín. 120, teto `size[1]`) → `resize_task` (âncora mantida; no topo, cresce para baixo). Medida chegando durante o estilo: reaplicada no `Styled`.
- **Monitores**: `display::Event::Displays` → `reconcile` (abre/fecha cópias de `monitor = "all"`) + reposiciona tudo. Chave de instância = `(id, device)`; o principal é `None`.
- **Tema do Windows**: `display::Event::Theme` (WinRT `UISettings`: cores e "Efeitos de transparência"; enviado ao iniciar e quando muda) → `Look`; `backdrop = "system"` copia a barra (Acrylic com transparência, sólido sem); claro/escuro ou material reaplicam o DWM, destaque só redesenha. Renderizador (`theme.renderer`, padrão CPU/tiny-skia; ADR 0001) vira `ICED_BACKEND` no início do `main` (o herdado é ignorado; `DEVLAND_RENDERER=cpu|gpu` força, para medir); na CPU o material é sempre sólido.
- **Pausa**: `winevents::Event::Covered` (todas as ilhas inteiramente cobertas por janelas acima delas na ordem Z) ou `display::Event::Screen(false)` (tela apagada/sessão bloqueada) → `nilo::set_paused(true)` + `Nilo::set_visible(false)` (coleta dorme numa `Condvar`, animação e vigia do Docker param; detalhes em `nilo/SUMMARY.md` e `frog-devland-win/SUMMARY.md`). Troca logada.
- **Win+D**: `winevents::Event::Desktop` — desktop em primeiro plano → `Layer::Raised` (acima do desktop, sem topmost); sai → `Layer::Desktop`.
- **Atalho**: `display::Event::Hotkey` (Win+Shift+D) → `Layer::Front` (topmost) + `winevents::set_front(true)`; `winevents::Event::Foreground` (> 400 ms depois) ou o atalho de novo → camada anterior + `set_front(false)` (o vigia reavalia a cobertura: jogo por cima volta a pausar). Ocupado: `HotkeyTaken` → log.
- **Largura**: borda de dentro, 6 px (`HTLEFT`; `HTRIGHT` se ancorada à esquerda; mín. 400 ou `size[0]`, máx. 1600) → `Resized` → vale para as cópias → 600 ms depois do último evento, `edit::apply` grava `size[0]`.
- **Opções**: `edit::apply` (fora da UI) → watcher → `reconcile`, como edição à mão.
- **Hot-reload**: watcher → parse/validação fora da UI → `reconcile`; inválida mantém a anterior e loga.
- **Dev**: amostra 1 s → `Msg::Sample`; Docker por eventos; Android, Projetos e Limpeza sob demanda; ações destrutivas = segurar 0,9 s (apagar arquivos: só a aba Limpeza; regras em `nilo/SUMMARY.md`). Detalhes em `crates/modules/nilo/SUMMARY.md`.
- **Teclado (pesquisa)**: clique na caixa → `nilo::keyboard_wanted` → app `style::set_keyboard(true)` (tira `NOACTIVATE`, ativa a ilha sob o cursor, senão a 1ª) e assina `Unfocused`; Esc, Enter, clicar fora, trocar de aba ou ilha coberta → `set_keyboard(false)`. Fora disso a ilha nunca pega o foco.

## Invariantes
- Sem polling, exceto o tick da Dev (ADR 0002). Nada de I/O na thread de UI (config, log, ações: threads/watcher).
- Caminhos de programas por API (`GetSystemWindowsDirectoryW`, Known Folders: `LocalAppData`, `RoamingAppData`, perfil), nunca por variável de ambiente; nunca `cmd /c`.
- Com o WSL (ou a distro) desligado, nada chama `wsl -d` nem toca `\\wsl.localhost` (não religa). WSL = só `vmmemWSL` (`vmmem` pode ser outra VM).
- Processo filho longo (`docker events`) só enquanto vale a condição; morto no `Drop`.
- Dados do Android seguem as variáveis do SDK (`ANDROID_AVD_HOME`, `ANDROID_USER_HOME`; só caminho local) e `%TEMP%`; programas, nunca.
- Config só é gravada por `edit::apply`. Fora dela, o app só grava em `%APPDATA%\frog-devland` / `%LOCALAPPDATA%\frog-devland` (log, estado, `cleanup.log`, pasta do Claude); `limpeza\NOTAS.md` é do usuário e nunca é sobrescrito. Tudo o que o app usa vem do repo (a skill da limpeza vai embutida). Registro: só HKCU (Run, AppUserModelId). UAC só para compactar o disco não esparso do WSL, com ele parado (esparso: `fstrim` sem admin), e para iniciar/parar serviço negado ao usuário (`sc.exe`).
- PATH só serve para achar o `.exe` e ler a versão do recurso; nada é executado por ele.
- `nvml.dll` só de System32.
- Captura do renderer (`debug-shot`) não existe no build normal.
