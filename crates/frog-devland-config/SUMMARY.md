# frog-devland-config — resumo
`config.toml` + `theme.toml`: tipos serde (`deny_unknown_fields`), defaults, validação agregada, watcher. Sem `unsafe`, sem GUI.

| Item | Forma | Nota |
|---|---|---|
| `load(dir)` / `parse(cfg, theme)` | `-> Result<Loaded, Vec<String>>` | arquivos ≤ 64 KiB; todos os erros de uma vez |
| `ensure_defaults(dir, mcp_port)` | — | grava `config/*.example.toml` se faltar (com a porta do MCP da instância); a pasta vem do app (`frog_devland_win::app::roaming_dir`) |
| `Config` | `{ islands: Vec<Island> (até 16), nilo: Nilo, mcp: Mcp }`, `needs_migration()` | `[[island]]`, `[nilo]`, `[mcp]` |
| `grid` | `COLS` 12 × `ROWS` 8, `Cells{x, y, w, h}` (`valid`, `overlaps`), `MIN_PUSHED` 2, `fit`, `push(old, want, others, min)` (puros; `push` encolhe as vizinhas pelo lado compartilhado até `min`, senão cai no `fit`) | ilhas visíveis que podem dividir monitor (`shares_monitor`: só `primary` × `secondary` não) não se sobrepõem |
| `Mcp` | `{ enabled (true), port (7457, ≥ 1024) }` | servidor MCP local |
| `Island` | `{ id, area: [col, linha, largura, altura], monitor, visible, module }` + legado `anchor`/`offset`/`size`, `cells()`, `legacy()` | `area` dentro da grade; sem `area` = config antiga (`cells()` converte: largura por `size[0]`/160, altura toda, lado da `anchor`); `module` ∈ `MODULES` (`["nilo", "tasks", "claude", "swamp"]`) |
| `Anchor` / `MonitorSel` | 9 âncoras (`align()`, `key()` = valor no TOML) / `Primary \| Secondary \| All` | — |
| `Nilo` | `{ distro, terminal_profile, msys_profile, projects, projects_wsl, android_sdk, android_studio, vscode, claude, notify }` | nomes 1–64 começando com letra/dígito, `[letras dígitos espaço ._-()]` (perfis aceitam `/`; nunca `;`); caminhos Windows `X:\…` ≤ 260 sem `..` nem `"<>|?*;:`; `projects_wsl` Linux absoluto sem `..`, `\` nem `:*?"<>|;`; `vscode`/`claude` terminam em `.exe`; vazio = detectar (em `projects*`: esconde o lado) |
| `Theme` | `{ mode: System\|Dark\|Light, backdrop: System\|Mica\|Acrylic\|None, renderer: Cpu\|Gpu, accent: System\|Fixed(Rgba), tint, space.edge }` | padrão: segue o Windows; `backdrop = "system"` copia a barra (acrílico com "Efeitos de transparência"); `tint` 0..1 (padrão 0,6) escurece/clareia o material; margem 16; `renderer` (padrão `cpu` = tiny-skia; `iced_backend()`) só vale ao iniciar |
| `watch::spawn(dir, f)` | handle | notify + debounce 150 ms; parse na thread do watcher |
| `edit::apply(dir, &Change)` / `edit` (puro) | `Change::{IslandArea, Areas, Migrate, IslandMonitor, NiloText, NiloBool, McpEnabled, Theme}` | Opções, bordas, modo layout e migração (`Migrate`: grava `area`, tira as chaves antigas e cria a ilha `tasks` no monitor da Dev, que vai para `[9,0,3,8]`; a `tasks` fica em `[0,0,9,8]` ou no maior espaço livre): `toml_edit` preserva comentários; valida o par inteiro antes; uma gravação por vez; tmp + rename |
