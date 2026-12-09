# ADR 0002 — Escopo: ilhas flutuantes no desktop (2026-12-06)

## Decisão
| Antes (M0–M5c) | Agora |
|---|---|
| Substituir a taskbar (dock, AppBar, fail-safe, guardian) | **Não** mexe na barra do Windows |
| Visual rudo (grafite, âmbar) | **Windows 11 / Fluent**: claro/escuro e destaque do sistema ao vivo; Mica/Acrylic só com `renderer = "gpu"` (ADR 0001) |
| Dock + painel lateral + flyouts (rede/som/⋯) | Só **ilhas no desktop**; hoje uma: **Dev** (`module = "nilo"`; abas Geral/Desenvolvimento/Docker/Android/Projetos + Opções) |
| Ilhas arrastáveis, recolhendo para a borda | Fixas pela config (âncora + offset), **atrás das janelas**; Win+D traz para cima |
| Só monitor principal | `monitor = "primary" \| "all"` por ilha |

Motivo: pedido do usuário (trocar de escopo; o código da barra foi apagado, não desligado).

## Removido
`core-windows`, `core-system`, `core-status`; em `frog-devland-win`: `taskbar`, `appbar`, `apps`, `audio`, `network`, `radios`, `icons`, `activate`, `process`, `runonce`, `console`, `shell_thread`; `failsafe.rs`, `--restore`/`--replace`/guardian/Ctrl+Alt+F12; `state.toml`; fontes Lucide/Phosphor; `scripts/test-failsafe.ps1`, `scripts/icons-subset.ps1`.

## Exceção de timer (polling documentado)
| Onde | Intervalo | Por quê |
|---|---|---|
| `nilo` (thread `devland-nilo`) | 1 s (processos a cada 2 s) | Uso de CPU/GPU, RAM e temperatura não têm evento no Windows; só existe amostragem. A thread só existe com a ilha Dev aberta; sem ninguém vendo (coberta, tela apagada, sessão bloqueada) pausa por evento, dormindo numa `Condvar`, sem tick. O boot do emulador Android (adb, a cada 2 s, só enquanto inicia) pega carona nesse tick. |
| `nilo` (portas, carona no tick de `devland-nilo`) | a cada 5 coletas (5 s) | Abrir/fechar porta em escuta não tem evento no Windows (`GetExtendedTcpTable` é só leitura). Só com a ilha visível e a aba Geral à vista; pausa junto com a coleta; a UI só é avisada se a lista mudou. |
| `nilo` (thread `devland-anim`) | 30/60 fps | Animação não tem evento. A thread só existe enquanto algo anima (segurar, deslize de aba, barra/esqueleto) com a ilha visível. |

## Consequências
- Sem risco de "sumir com a barra": nada de fail-safe.
- Mais leve: menos threads e janelas; NVML (driver NVIDIA) entra quando a Dev está aberta.
- CPU sem temperatura (o Windows não expõe sem driver/admin); GPU via NVML ou PDH.
- Notificações nativas (AUMID `FrogDevland.Ilhas` em `HKCUSoftwareClassesAppUserModelId`); o Windows decide ("Não perturbe", tela cheia).
- Docker por evento (`docker events`), não por polling. O custo é que o `wsl.exe` vivo **impede o desligamento do WSL por ociosidade** enquanto a ilha está visível e o WSL está ligado. Com a ilha coberta, o vigia cai. "Segure para desligar" sempre funciona.
