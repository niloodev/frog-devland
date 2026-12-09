# frog-devland-config — resumo
`config.toml` + `theme.toml`: tipos serde (`deny_unknown_fields`), defaults, validação agregada, watcher. Sem `unsafe`, sem GUI.

| Item | Forma | Nota |
|---|---|---|
| `load(dir)` / `parse(cfg, theme)` | `-> Result<Loaded, Vec<String>>` | arquivos ≤ 64 KiB; todos os erros de uma vez |
| `ensure_defaults(dir)`, `default_dir()` | — | grava `config/*.example.toml` se faltar; `%APPDATA%\frog-devland` |
| `Config` | `{ islands: Vec<Island> (até 16), nilo: Nilo }` | `[[island]]`, `[nilo]` |
| `Island` | `{ id, anchor, offset, size, monitor, visible, module }` | size 48..1600 (`[1]` = altura máxima: a Dev encolhe até o conteúdo, mín. 120, e rola acima), offset ±4000, `module` ∈ `MODULES` (`["nilo"]`) |
| `Anchor` / `MonitorSel` | 9 âncoras (`align()`, `key()` = valor no TOML) / `Primary \| Secondary \| All` | — |
| `Nilo` | `{ distro, terminal_profile, msys_profile, projects, projects_wsl, android_sdk, android_studio, vscode, claude, notify }` | nomes 1–64 começando com letra/dígito, `[letras dígitos espaço ._-()]` (perfis aceitam `/`; nunca `;`); caminhos Windows `X:\…` ≤ 260 sem `..` nem `"<>|?*;:`; `projects_wsl` Linux absoluto sem `..`, `\` nem `:*?"<>|;`; `vscode`/`claude` terminam em `.exe`; vazio = detectar (em `projects*`: esconde o lado) |
| `Theme` | `{ mode: System\|Dark\|Light, backdrop: System\|Mica\|Acrylic\|None, renderer: Cpu\|Gpu, accent: System\|Fixed(Rgba), tint, space.edge }` | padrão: segue o Windows; `backdrop = "system"` copia a barra (acrílico com "Efeitos de transparência"); `tint` 0..1 (padrão 0,6) escurece/clareia o material; margem 16; `renderer` (padrão `cpu` = tiny-skia; `iced_backend()`) só vale ao iniciar |
| `watch::spawn(dir, f)` | handle | notify + debounce 150 ms; parse na thread do watcher |
| `edit::apply(dir, &Change)` / `edit` (puro) | `Change::{IslandSize, IslandMonitor, IslandAnchor, NiloText, NiloBool, Theme}` | menu Opções e largura: `toml_edit` preserva comentários; valida o par inteiro antes; uma gravação por vez; tmp + rename |
