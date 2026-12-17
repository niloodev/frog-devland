<p align="center">
  <img src="./docs/assets/frog-devland-banner.png" alt="Frog Devland — desktop islands for developers on Windows 11" width="100%">
</p>

<h4 align="center">Floating desktop "islands" for Windows 11 developers: system, WSL, Docker, Android emulators, projects and PC cleanup in a small native window that follows the Fluent look. Built in Rust with <a href="https://iced.rs/" target="_blank">iced</a>.</h4>

<p align="center">
  <a href="#about">About</a> •
  <a href="#install">Install</a> •
  <a href="#setup">Setup</a> •
  <a href="#production">Production</a> •
  <a href="#architecture">Architecture</a> •
  <a href="#tools">Tools</a> •
  <a href="#author">Author</a>
</p>

## About

- A **Dev island** that lives on the desktop (it doesn't replace the taskbar), with a side rail of tabs:
  - **General**: CPU / GPU / memory, and listening ports (including Docker's) with hold-to-stop.
  - **Development**: WSL (state, memory use vs. limit, virtual disk usage and compaction, distro tools) and Windows (shortcuts, Android Studio and emulators, tool versions, environment variables).
  - **Docker**: containers grouped by compose project, start / restart / logs / hold-to-stop, driven by `docker events` (no polling).
  - **Projects**: Windows and WSL project folders with git branch and recents.
  - **Cleanup**: C: drive space, known caches, Docker images, Android emulator wipe, and a one-click **Claude Code** session with a bundled `limpeza-pc` skill for the parts that need judgment (or ask Wooglet, when Swamp Land is on).
  - **Options**: everything editable from the UI, written back to `config.toml` with comments kept.
- A **Task Land island**: kanban boards in the Fluent look of the Dev island, with the task opening in a side panel (multiple boards, drag-and-drop columns and cards, Markdown descriptions with pasted images, labels, priority, due dates, checklists).
- A **Claude Land island**: your Claude plan limits (5-hour session and weekly, with reset times and toasts at 80% / 95%) read from the Claude Code status line, and your Claude Code sessions (pin favorites, resume in Windows Terminal). Windows and WSL Claude Code are summed; WSL is only read while the distro is running.
- A **Swamp Land island**: Wooglet, a pixel frog that fronts a headless Claude Code session (approvals, questions, plan mode, permission modes, queue, daily memory).
- A **12 × 8 grid** for the islands: each one takes a rectangle of cells and they never overlap. Resize by dragging an edge (it snaps), or press **Win+Shift+G** for layout mode.
- A local **MCP server** (`http://127.0.0.1:7457/mcp`, loopback only) exposing everything the app knows (system, WSL, Docker, Android, projects, processes, services, windows, ports, layout) plus full Task Land editing; one click in Options registers it with Claude Code.
- Native and light: no Electron / WebView, idle RAM budget of **≤ 200 MB**, no polling loops (one documented 1 s tick), nothing runs on the UI thread.
- Follows **Windows 11**: light / dark theme and the system accent color, Segoe Fluent icons. Lightweight CPU renderer by default (~25 MB); optional GPU renderer for Mica / Acrylic.
- Destructive actions are always **hold-to-confirm** (0.9 s). The app never starts WSL on its own.
- UI text is in Portuguese (pt-BR).

## Setup

- Windows 11, with the [Rust toolchain](https://www.rust-lang.org/tools/install) (1.88 or above, MSVC).
- Optional: WSL 2, Docker inside the distro, Android SDK, Windows Terminal, [Claude Code](https://claude.com/claude-code).
- Run (`cargo run -p frog-devland`) to launch in development. For Swamp Land memory hooks, build the hook once: `cargo build -p frog-swamp-hook`.
- On first run, the config is created at `%APPDATA%\frog-devland\config.toml` (from [`config/config.example.toml`](./config/config.example.toml)); edit it there or through the Options tab.
- Shortcuts: **Win+Shift+D** brings the islands to the front; **Win+Shift+G** opens layout mode.

## Install

1. Download `frog-devland-<version>-windows-x64.zip` from the [latest release](https://github.com/niloodev/frog-devland/releases/latest) (check it against `SHA256SUMS.txt` if you like).
2. Extract the three files (`frog-devland.exe`, `frog-statusline.exe` for the Claude Land status line, `frog-swamp-hook.exe` for Swamp Land memory) into a folder of your own, e.g. `%LOCALAPPDATA%\Programs\frog-devland\`, and run `frog-devland.exe`. Keep them in the same folder. They are unsigned, so SmartScreen may ask for confirmation on the first run.
3. Turn on **Start with Windows** in the Options tab. To update, close the app and replace the three `.exe` files; your config in `%APPDATA%\frog-devland` stays.

## Production

Releases are built by GitHub Actions ([`release.yml`](./.github/workflows/release.yml)) on every `v*` tag: lint, tests, release build, then a `.zip` with the three executables and its checksum are attached to the release.

```bash
git tag v0.1.0 && git push origin v0.1.0
```

Or build the optimized executable locally:

```bash
cargo build --release -p frog-devland -p frog-statusline -p frog-swamp-hook
```

The binaries are written to `target/release/` (`frog-devland.exe`, `frog-statusline.exe` and `frog-swamp-hook.exe`, side by side; no runtime needed). Enable "Start with Windows" in the Options tab.

## Architecture

- **App** (`app/frog-devland`): window lifecycle, islands, theme, hotkey, config hot-reload.
- **Win** (`crates/frog-devland-win`): the only crate with `unsafe` / FFI (Win32, DWM, WinRT), every block with a `// SAFETY:` note.
- **Config** (`crates/frog-devland-config`): `config.toml` / `theme.toml`, validation, watcher and UI edits.
- **UI** (`crates/frog-devland-ui`): Fluent design tokens and the component kit (panels, rail, segmented, skeletons, meters).
- **Modules** (`crates/modules/*`): `nilo` (the Dev island and its tabs), `tasks` (Task Land), `claude` (Claude Land), `swamp` (Swamp Land); small helper binaries `frog-statusline` and `frog-swamp-hook`.
- `vendor/iced_wgpu` carries a small patch for DX12 + DirectComposition transparency ([`DEVLAND_PATCH.md`](./vendor/iced_wgpu/DEVLAND_PATCH.md)).
- Details in [`ARCHITECTURE.md`](./ARCHITECTURE.md), [`MODULES.md`](./MODULES.md), each crate's `SUMMARY.md` and the ADRs in [`docs/adr`](./docs/adr).

## Tools

This application uses the following open-source packages:

##### Core ones.

- [Rust](https://www.rust-lang.org/) (Systems programming language)
- [iced](https://iced.rs/) (Cross-platform GUI library; tiny-skia CPU renderer, optional wgpu)
- [windows-rs](https://github.com/microsoft/windows-rs) (Win32 / WinRT bindings)

##### Data.

- [serde](https://serde.rs/), [toml](https://github.com/toml-rs/toml) and [toml_edit](https://github.com/toml-rs/toml) (Config parsing and comment-preserving edits)
- [serde_json](https://github.com/serde-rs/json) (Windows Terminal profiles)
- [notify](https://github.com/notify-rs/notify) (Config hot-reload)

##### Code formatter, and other environment development tools.

- [Clippy](https://github.com/rust-lang/rust-clippy) (Rust [linter](https://sourcelevel.io/blog/what-is-a-linter-and-why-your-team-should-use-it)), run with `-D warnings`
- [Claude Code](https://claude.com/claude-code) review agents in [`.claude/agents`](./.claude/agents) (security, performance, docs, visual)

## Author

**made by niloodev | Ezequiel Nilo**

Distributed under the **MIT** license. See [`LICENSE`](./LICENSE) for more details.

**ANY TIPS OR FEEDBACK IS HIGHLY APPRECIATED! 🐸**

---
