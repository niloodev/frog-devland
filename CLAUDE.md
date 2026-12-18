# Frog Devland — notas para o Claude

- Responda em português. Docs curtas, em tópicos/tabelas; `///` em 1–3 linhas.
- Contexto: leia `ARCHITECTURE.md`, `MODULES.md` e o `SUMMARY.md` do crate antes do código.
- Todo `unsafe`/FFI fica em `crates/frog-devland-win`, sempre com `// SAFETY:`.
- Proibido: polling em loop (exceção: tick de 1 s da ilha Dev, ADR 0002), Electron/WebView, I/O na thread de UI, `cmd /c`.
- Escopo: ilhas flutuantes no desktop (não substitui a barra do Windows; ADR 0002). Visual: Windows 11 (Fluent), segue claro/escuro e a cor de destaque do sistema; tokens em `frog-devland-ui/SUMMARY.md`; padrões de tela (sub-abas, listas, estados) em `docs/DESIGN.md`.
- Plano/roadmap: `docs/ROADMAP.md`. Medição: `scripts/measure-idle.ps1` (roda como instância `measure`, porta 7459; para o `DwmCpuPct` valer, pare o Frog Devland antes). Orçamento: ≤ 200 MB (ADR 0001).
- `vendor/iced_wgpu` e `vendor/iced_tiny_skia` têm patch (`DEVLAND_PATCH.md` em cada); reaplicar ao atualizar o iced.
- Captura do renderer (vale com a tela bloqueada): `cargo build --release -p frog-devland --features debug-shot` + `DEVLAND_DEBUG_SHOT=<pasta>` (+ `DEVLAND_FIXTURE=base` para dados fixos; o `visual-check` faz tudo isso).

## Design com o Impeccable (toda mudança de UI)
Skill `impeccable` (global, em `~/.claude/skills/impeccable`; se faltar, avise e siga com `docs/DESIGN.md`).
- **Antes de editar**: carregue a skill no modo *Operate* e leia `reference/operate.md` e `reference/craft-floor.md`. Tela nova: `shape` primeiro. Ajuste: o comando do caso (`layout`, `typeset`, `clarify`, `quieter`, `harden`…).
- **Quem manda**: pedido do usuário > `docs/DESIGN.md` (Fluent do Windows 11) > Impeccable. Padrão novo entra no `docs/DESIGN.md`. Decisão de UX: perguntar antes.
- **App nativo (iced)**: não usar `detect`, `live`, `generate` nem `hooks` (só leem web). A evidência visual é a captura `debug-shot`, no escuro e no claro, sempre com uma cópia da config (`--config`).
- **No fim**: `critique` nas telas alteradas, feita pelo `visual-reviewer`. P0 e P1 se resolvem na hora; P2 e P3 vão ao usuário.

## Workflow obrigatório por feature
Feature só está concluída depois de:
1. `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace` verdes.
2. Rodar **em paralelo** os 5 agentes sobre o diff: `security-reviewer`, `performance-reviewer`, `docs-reviewer`, `visual-reviewer`, `portability-reviewer` (`.claude/agents/`).
   Testar sem tocar na instância instalada: `scripts/run-dev.ps1` (instância `dev`) e `scripts/guard.ps1` antes/depois.
   Regressão visual: `scripts/visual-check.ps1` (base com `-Update` antes de mexer; relatório em `target/visual/diff/report.html`; cenários `base`, `en`, `pseudo`; ver `tests/visual/README.md`): a pasta vai ao `visual-reviewer`. Mudança de propósito = base nova no mesmo commit, com o motivo.
   Com UI, passe ao `visual-reviewer` as telas alteradas, a pasta das capturas e o caminho absoluto da skill `impeccable`.
3. Resolver os achados. Se houver UI, pedir a validação visual do usuário em execução (trabalho autônomo: acumular em `docs/VALIDAR.md`).
