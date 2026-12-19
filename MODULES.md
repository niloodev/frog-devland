# Módulos de ilha

Texto de tela sempre com `t!("pt", "en")` (ADR 0006); o que vai a modelo, ao MCP e ao log fica em pt-BR.

Cada `[[island]]` mostra um módulo (`module = "<id>"`; no arquivo da v1.0, `dev` = `nilo` e `agents` = `claude`: `module_id`). Capturas (`debug-shot`): `debug_steps()`, `debug_step(i)` e, com a feature `fixture`, `fixture(cenário)` (dados fixos; ver `tests/visual/README.md`). Contrato informal (sem trait ainda). Teclado: `keyboard_wanted()`/`keyboard_lost()` quando o módulo tem campo de texto.

| Item | Forma |
|---|---|
| Estado | struct com `Default`; `configure(&cfg, ctx)` na config nova (`ctx` = o que o módulo precisa fora da sua seção) |
| Mensagens | `enum Msg` (Clone, Debug); `update(&mut self, Msg) -> Task<Msg>` |
| View | `view(&self, &Look) -> Element<Msg>`; só tokens de `frog-devland-ui`; o app põe a raiz (`ui::window`) |
| Dados | `subscription(&self) -> Subscription<Msg>`, assinada só com a ilha aberta; processo longo só enquanto vale a condição (morto no `Drop`) |
| Ações externas | threads curtas, argv sem shell, caminhos por API |

| Módulo | Status | Fonte dos dados | Threads / timers |
|---|---|---|---|
| `nilo` (ilha Dev) | ✅ I4 + v3 + v4 + I4.4 Limpeza + I4.6 Processos + E5 adaptável (`crates/modules/nilo`) | ambiente (`frog-devland-env`: WSL opcional, Docker no Windows/WSL/nenhum, WT ou console, shells), sysinfo, processos (Toolhelp + `GetProcessTimes`), janelas da barra (`EnumWindows` por evento), portas (`GetExtendedTcpTable`), registro, PATH + versão do .exe, `docker ps -a`/`events` (`docker.exe` ou na distro), `wsl --exec <x> --version`, AVDs/adb, `.git/HEAD`, `settings.json` do WT, `docker system df`, tamanho de caches/AVDs e espaço do C: (só ao abrir/↻) — detalhes em `nilo/SUMMARY.md` | `devland-nilo` 1 s (+ portas 5 s com Geral à vista, processos e serviços 2 s com a sub-aba à vista, enviados só se mudaram; distro WSL1: `wsl --list --running` a cada 30 s, 2 s ligando/desligando, só no tick com a ilha à vista; ADR 0002); janelas por evento (`winevents`, só com Apps à vista) e bandeja pelo registro `NotifyIconSettings` (cache 30 s); `devland-menu` sob demanda; `devland-docker` por evento; `devland-anim` só animando |
| `tasks` (Task Land) | ✅ I5.2 + I8.2 + I8.3 (`crates/modules/tasks`; skill global `/tarefas`) | `%APPDATA%\<app>\tasks\tasks.json` + `img\` (PNG) + `arquivadas\` (`.md`), área de transferência (Ctrl+V) | nenhum timer; `devland-io` (ler/gravar, imagens, `.md` das arquivadas), `devland-wait` (400 ms antes de gravar), `devland-menu`, `devland-launch` (links `http(s)` da descrição, "Abrir arquivadas" no Explorer), `window::frames` só enquanto segura "excluir" |
| `claude` (Agent Land) | ✅ I9 + Codex (v1.0) (`crates/modules/claude`; exe `frog-statusline`) | `status.json` da status line do Claude Code, `~/.claude/projects/**/*.jsonl` (índice incremental) (sem as do lar do Wooglet) + `\\wsl.localhost\<distro>\<home>\.claude\projects` (só com a distro rodando), `~/.claude/sessions`, plano do `.credentials.json` (só tipo e tier), rollouts do Codex (`$CODEX_HOME/sessions`, só Windows, nas varreduras completas); lê e grava a `statusLine` do `settings.json` (Windows e WSL), `pins.json` | nenhum timer; vigia `devland-claude-watch` (+ notify), `devland-io` (índice, rollouts do Codex, settings, pins, `wsl --list --running`), `devland-wait` (reset de cada janela; erro de 8 s), `devland-menu`, `devland-launch` (toasts, retomar); `window::frames` só animando |
| `setup` (janela de configuração) | ✅ v1.0 (`crates/modules/setup`) | `frog-devland-env::detect`, config, status line do Claude Code | `devland-io` (detecção, "Aplicar", manutenção); não é ilha: janela normal, só aberta sob demanda |
| `swamp` (Swamp Land) | ◐ I10 (`crates/modules/swamp`; exe `frog-swamp-hook`) | stream-json de um `claude -p` (cwd = lar do Wooglet: `[swamp] home` ou `app::swamp_home`), `sessao.json` do dia, sprite embutido | `devland-swamp-out`/`-in` (sessão aberta), `devland-swamp-clock` (dorme até o próximo prazo; oculta: só o do sono), `devland-io` (lar, config do app, `claude.exe`, sessão do dia, Desfazer do "Sempre permitir"); conversa nova: transcripts dos dias anteriores saem no pool do iced, `devland-menu` (cabeçalho), `devland-launch` (pasta do lar, links); `window::frames` só segurando |

Módulo novo: crate em `crates/modules/<x>`, id em `frog_devland_config::MODULES`, ramo no `view`/`subscription` do app, `debug_steps`/`debug_step` e a feature `fixture` (no `debug-shot = [...]` de `app/frog-devland/Cargo.toml`), `SUMMARY.md` e uma linha aqui.
