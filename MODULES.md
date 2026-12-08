# Módulos de ilha

Cada `[[island]]` mostra um módulo (`module = "<id>"`). Contrato informal (sem trait ainda):

| Item | Forma |
|---|---|
| Estado | struct com `Default`; `configure(&cfg, ctx)` na config nova (`ctx` = o que o módulo precisa fora da sua seção) |
| Mensagens | `enum Msg` (Clone, Debug); `update(&mut self, Msg) -> Task<Msg>` |
| View | `view(&self, &Look) -> Element<Msg>`; só tokens de `frog-devland-ui`; o app põe a raiz (`ui::window`) |
| Dados | `subscription(&self) -> Subscription<Msg>`, assinada só com a ilha aberta; processo longo só enquanto vale a condição (morto no `Drop`) |
| Ações externas | threads curtas, argv sem shell, caminhos por API |

| Módulo | Status | Fonte dos dados | Threads / timers |
|---|---|---|---|
| `nilo` (ilha Dev) | ✅ I4 + v3 + v4 + I4.4 Limpeza (`crates/modules/nilo`) | sysinfo, portas (`GetExtendedTcpTable`), registro, PATH + versão do .exe, `docker ps -a`/`events`, `wsl --exec <x> --version`, AVDs/adb, `.git/HEAD`, `settings.json` do WT, `docker system df`, tamanho de caches/AVDs e espaço do C: (só ao abrir/↻) — detalhes em `nilo/SUMMARY.md` | `devland-nilo` 1 s (+ portas 5 s com Geral à vista; ADR 0002); `devland-docker` por evento; `devland-anim` só animando |

Módulo novo: crate em `crates/modules/<x>`, id em `frog_devland_config::MODULES`, ramo no `view`/`subscription` do app, `SUMMARY.md` e uma linha aqui.
