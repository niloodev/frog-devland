# Frog Devland — notas para o Claude

- Responda em português. Docs curtas, em tópicos/tabelas; `///` em 1–3 linhas.
- Contexto: leia `ARCHITECTURE.md`, `MODULES.md` e o `SUMMARY.md` do crate antes do código.
- Todo `unsafe`/FFI fica em `crates/frog-devland-win`, sempre com `// SAFETY:`.
- Proibido: polling em loop (exceção: tick de 1 s da ilha Dev, ADR 0002), Electron/WebView, I/O na thread de UI, `cmd /c`.
- Escopo: ilhas flutuantes no desktop (não substitui a barra do Windows; ADR 0002). Visual: Windows 11 (Fluent), segue claro/escuro e a cor de destaque do sistema; tokens em `frog-devland-ui/SUMMARY.md`; padrões de tela (sub-abas, listas, estados) em `docs/DESIGN.md`.
- Plano/roadmap: `docs/ROADMAP.md`. Medição: `scripts/measure-idle.ps1` (pare o Frog Devland antes: instância única). Orçamento: ≤ 200 MB (ADR 0001).
- `vendor/iced_wgpu` tem patch (`DEVLAND_PATCH.md`); reaplicar ao atualizar o iced.
- Captura do renderer (vale com a tela bloqueada): `cargo build --release -p frog-devland --features debug-shot` + `DEVLAND_DEBUG_SHOT=<pasta>`.

## Workflow obrigatório por feature
Feature só está concluída depois de:
1. `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace` verdes.
2. Rodar **em paralelo** os 4 agentes sobre o diff: `security-reviewer`, `performance-reviewer`, `docs-reviewer`, `visual-reviewer` (`.claude/agents/`).
3. Resolver os achados. Se houver UI, pedir a validação visual do usuário em execução (trabalho autônomo: acumular em `docs/VALIDAR.md`).
