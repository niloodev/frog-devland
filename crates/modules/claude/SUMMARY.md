# claude — resumo (ilha Claude Land)
`module = "agents"` (aceita `claude`). Limites da conta Claude (sessão de 5 h e semana) e sessões do Claude Code (Windows + WSL), com sessões fixadas. Sem `unsafe`, sem timer: vigia de arquivos, um despertador por janela de limite e `window::frames` só animando (esqueleto, "Ligando…").

| Item | Forma | Nota |
|---|---|---|
| `Claude::{configure(Cfg, visible), set_visible, set_dark, update, view, subscription, debug_steps, debug_step}` | `Cfg{claude, distro, profile, notify}` (do `[dev]`), `Msg` | o app só chama `configure` com uma ilha `claude` na config; escondida, o índice só marca e lê ao aparecer (também dispara resets vencidos durante a suspensão) |
| Fonte dos limites | status line do Claude Code (`rate_limits.five_hour/seven_day`, documentada) → `frog-statusline.exe` → `%APPDATA%\<app>\claude\status.json` | só atualiza com uma sessão aberta; não vê o uso do claude.ai; só Pro/Max |
| `claude-status` (crate) | `Status`, `Window`, `from_statusline`, `merge`, `parse`, `live`, `line`, `band`, `to_json`; `FILE`, `EXE`, `MAX_BYTES` (64 KiB) | puro; guarda também o `transcript_path` da sessão; janela vencida não volta |
| `frog-statusline` (bin) | stdin → `merge` com o anterior → `status.json` (tmp por PID + rename) → imprime `Opus 5.5 · 5h 42% · semana 18%` | erro = não grava, nunca falha alto; no WSL roda pelo interop |
| `settings` | `state`, `turn_on(local, Target)`, `turn_off`, `windows()`, `wsl(home, distro)` | "nossa" = só a linha desta instância (` --instance <nome>` no fim fora da padrão); a instância de teste não liga nem desliga (ADR 0005); só a chave `statusLine` muda (ordem mantida); "nossa" = o programa do comando é o `frog-statusline.exe` (caminho mudou = troca o comando); exe com `$ % ! ' "` recusado; WSL entre aspas simples; `settings.json` link = grava no alvo; backup `settings<tag>.backup.json` e anterior `previous-statusline<tag>.json` (`tag` = "" ou `.wsl.<distro>`) em `%LOCALAPPDATA%\<app>\claude-land` |
| `index` | `load`, `scan(roots)`, `read_paths(files)`, `save`, `keep` (fixadas) | `.jsonl` de `projects/*` + `subagents` (sem seguir link); só bytes novos (offset por arquivo); linha incompleta fica para depois, > 8 MiB pulada; filtro `memchr`; dedupe por hash FNV do `message.id` (4 por arquivo); 60 sessões (+ fixadas); sem contar tokens; raiz não lida (WSL parado) mantém os offsets |
| Leituras do índice | varredura completa (início, volta de escondida, distro trocada, rajada > 64 arquivos): Windows, depois WSL; rápida: só os `.jsonl` da rajada ou o `transcript_path` do WSL; sessões abertas mudaram: só resume | uma por vez (o resto espera); `index.json` gravado nas completas e no máximo a cada 30 s nas rápidas |
| WSL | `data::wsl::{home, unc, mnt_path}` | distro consultada (`wsl --list --running`) antes de cada acesso, sem cache; parada ou sem resposta = nada toca o `\\wsl.localhost`. Só o `$HOME` do usuário padrão (`printenv HOME`, em cache por distro). Ligar/desligar também lá (1ª etapa confere a distro de novo). Sessões abertas: só as do Windows |
| `data` | `read_status`, `read_plan`, `read_live`, `summarize(live, now, pins, hide)` (só as sessões; `Cfg.hide` = pastas fora da lista, o lar do Wooglet), `Alerts`, `read_pins`/`write_pins` (≤ 24), `when` | plano: só `subscriptionType`/`rateLimitTier` do `.credentials.json` (o token é pulado pelo parser); abertas: `~/.claude/sessions/<pid>.json` com processo `claude*.exe` vivo (`.key` nunca lido); arquivos nossos lidos com teto de 64 KiB |
| `watch` | `spawn(Dirs, on(Burst))` | `devland-claude-watch` (+ thread do notify): `status.json`, `~/.claude/{settings,.credentials}.json`, `projects` (recursivo), `sessions`; rajada fecha com 700 ms de silêncio ou 2 s; pasta criada depois só vale ao reiniciar a ilha |
| Avisos | toast em 80% e 95% (uma vez por faixa e janela, `alerts.json`) e "renovado" no reset se tinha avisado; seguem `dev.notify` | um despertador `devland-wait` por janela (reset novo substitui) |
| Capturas (`debug-shot`) | `debug_steps` (6), `debug_step(i)`, `fixture(cenário)` (feature `fixture`, `fixture.rs`) | passos: base (42%/18%, 6 sessões, 2 fixadas, 1 aberta), status line de outro, confirmação de ligar, limites altos + WSL sem a status line, primeiro uso, erros; relógio congelado (10/03/2026 14:30, formatado em UTC); com dados fixos, `update` descarta tudo e nada é lido |
| Retomar | `nilo::claude_resume` (Windows) / `nilo::claude_resume_wsl` (perfil + `wsl -d --cd`, `bash -lc "exec claude --resume <id>"`) | id 8–64 de hex e `-`, sem `-` no início |

## Tela (`view.rs`; visual em `docs/DESIGN.md` › Claude Land)
- Estados de Limites: esqueleto (altura do pronto), ligar com confirmação inline, "Ligando…/Desligando…", aguardando 1ª resposta, conta sem limites, reset passado (0% "renovou…"), `settings.json` ilegível (com "Tentar de novo"), aviso do WSL sem a status line.
- Erros de ação aparecem no cartão de onde saíram (Limites ou Sessões), com título pela origem; somem em 8 s.
- Limites na tela: sessões fixadas + 12 recentes.

## Invariantes
- Grava só em `%APPDATA%\<app>\claude` (`status.json`, `alerts.json`, `pins.json`), `%LOCALAPPDATA%\<app>\claude-land` e, com confirmação, na chave `statusLine` dos `settings.json` do Claude Code.
- Nunca lê nem guarda o token OAuth. Tudo de disco fora da UI (`devland-io`).
