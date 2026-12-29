<p align="center">
  <img src="./docs/assets/frog-devland-banner.png" alt="Frog Devland: desktop islands for developers on Windows 11" width="100%">
</p>

<h4 align="center">Floating desktop "islands" for Windows 11 developers: system, WSL, Docker, Android emulators, projects, tasks, your AI coding agents and PC cleanup, in small native windows that follow the Fluent look. Built in Rust with <a href="https://iced.rs/" target="_blank">iced</a>.</h4>

<p align="center">
  <a href="#about">About</a> •
  <a href="#install">Install</a> •
  <a href="#your-setup">Your setup</a> •
  <a href="#ai-agents">AI agents</a> •
  <a href="#configuration">Configuration</a> •
  <a href="#production">Production</a> •
  <a href="#architecture">Architecture</a> •
  <a href="#tools">Tools</a> •
  <a href="#author">Author</a>
</p>

<p align="center"><a href="./README.pt-BR.md">Leia em português</a></p>

## About

- A **Dev island** that lives on the desktop (it doesn't replace the taskbar), with a side rail of tabs:
  - **General**: CPU / GPU / memory, and listening ports (including Docker's) with hold-to-stop.
  - **Development**: WSL (state, memory use vs. limit, virtual disk usage and compaction, distro tools) and Windows (shells, Android Studio and emulators, tool versions, environment variables).
  - **Docker**: containers grouped by compose project, start / restart / logs / hold-to-stop, driven by `docker events` (no polling). Works with Docker, Podman or Rancher Desktop on Windows, or Docker inside a WSL distro.
  - **Projects**: one or two project folders (Windows and/or WSL), with git branch.
  - **Processes**: apps, processes and services.
  - **Cleanup**: system drive space, known caches, package caches (npm, pnpm, Gradle, NuGet, cargo), Docker images, Android emulator wipe, and a one-click agent session with a bundled cleanup skill.
  - **Options**: everything editable from the UI, written back to `config.toml` with comments kept.
- A **Task Land island**: kanban boards (multiple boards, drag-and-drop, Markdown descriptions with pasted images, labels, priority, due dates, checklists, short task keys like `F-12`, archiving done tasks to Markdown files).
- An **Agent Land island**: usage limits and sessions of your AI coding agents (Claude Code, Codex, Copilot CLI and opencode), with pinning, renaming and "Resume" in a terminal.
- A **Swamp Land island**: Wooglet, a pixel frog that fronts a headless Claude Code session (approvals, questions, plan mode, queue, daily memory).
- A **setup assistant** on first run: language, what it found on your machine, project folders, AI agents and islands. Nothing is written until you press Apply.
- A **12 × 8 grid** for the islands. Resize by dragging an edge, or press **Win+Shift+G** for layout mode; **Win+Shift+D** brings the islands to the front.
- A local **MCP server** (`http://127.0.0.1:7457/mcp`, loopback only, token-protected on new installs) exposing what the app knows plus full Task Land editing.
- Native and light: no Electron / WebView, idle RAM budget of **≤ 200 MB** (about 25 MB with the default CPU renderer), no polling loops, nothing runs on the UI thread.
- Follows **Windows 11**: light / dark theme and the system accent color. Interface in **English and Portuguese (Brazil)**.
- Destructive actions are always **hold-to-confirm** (0.9 s). The app never starts WSL on its own.

## Install

1. Download `frog-devland-<version>-windows-x64.zip` from the [latest release](https://github.com/niloodev/frog-devland/releases/latest) (check it against `SHA256SUMS.txt` if you like).
2. Extract the four files (`frog-devland.exe`, `frog-statusline.exe`, `frog-swamp-hook.exe`, `frog-mcp-bridge.exe`) into a folder of your own, e.g. `%LOCALAPPDATA%\Programs\frog-devland\`, and keep them together. They are unsigned, so SmartScreen may ask for confirmation on the first run.
3. Run `frog-devland.exe`: the setup assistant opens. You can run it again any time from **Dev › Options › Review settings**, which also has **Repair integrations**, **Remove integrations** and **Export diagnostics**.
4. **Updates** (off by default; choose in the assistant or in **Dev › Options › General**): *Notify* tells you and downloads only when you ask; *Automatic* downloads the new version from GitHub, checks its signature and asks to restart (if you don't click, it switches next time the app opens). If the new version doesn't open, the previous one comes back. By hand: close the app and replace the four files. Your settings in `%APPDATA%\frog-devland` always stay.

## Your setup

| Requirement | Notes |
|---|---|
| Windows 11 x64 | Officially supported. Windows 10 works on a best-effort basis. |
| WSL 2 (optional) | Any distro (the default one is picked). Without WSL, the WSL parts stay hidden. |
| Containers (optional) | Docker Desktop, Podman or Rancher Desktop on Windows, or Docker Engine inside a WSL distro. `auto` prefers `docker.exe` on Windows, then Docker in WSL, then Podman or nerdctl. |
| Windows Terminal (optional) | Without it, terminals open in a regular console window. |
| Shells | PowerShell 7 / Windows PowerShell, Git Bash, MSYS2 and Cygwin are detected. |
| Editor (optional) | VS Code, VS Code Insiders or a JetBrains IDE; pick the default in Options. |
| Android SDK (optional) | Emulators and Android Studio. |
| AI agents (optional) | Claude Code, Codex, Copilot CLI, Antigravity, opencode. See [AI agents](#ai-agents). |

## AI agents

| | Claude Code | Codex |
|---|---|---|
| Detected | `claude.exe` (PATH, native installer, WinGet, MSYS2 home) | `codex.exe` (PATH, WinGet, the npm package's binary) |
| MCP registration | `claude mcp add` (with the token header) | `codex mcp add` (token in `~/.codex/config.toml`) |
| `/tarefas` skill | `~/.claude/skills` | `~/.agents/skills` |
| Agent Land | limits through the status line, sessions from transcripts (Windows and WSL) | limits and sessions from its rollout files (Windows and WSL) |
| Resume a session | `claude --resume <id>` | `codex resume <id>` |
| Wooglet (Swamp Land) | yes | no |

Also on Windows (from WinGet, their installer or npm):

| | Copilot CLI | Antigravity (`agy`) | opencode |
|---|---|---|---|
| MCP registration | yes | yes | yes |
| `/tarefas` skill | `~/.agents/skills`, one copy shared with Codex | same | same |
| Sessions and Resume in Agent Land | yes | no (it only lists them after sign-in) | yes |
| Limits | no | no | no |

Agents running **inside WSL** reach the Windows MCP server through `frog-mcp-bridge.exe` (a stdio bridge started over WSL interop), with no change to WSL networking. The setup assistant (Options › Review settings › AI agents) registers it in the Claude Code and Codex installed in the distro, while it is running.

## Configuration

- `%APPDATA%\frog-devland\config.toml` and `theme.toml` (hot-reloaded). Format v2: `[dev]`, `[agents]`, `[swamp]` (`home` must be inside your user folder), `[mcp]`, `language` (`auto`, `pt-BR` or `en`), `updates` and `auto_update`.
- Unknown keys or values only produce a warning in the log, so newer configs keep working.
- **Upgrading from 0.7.x**: your config is migrated once (values and comments kept) and saved as `config.toml.antes-v1`. To go back to 0.7.x, restore that file.
- Logs: `%LOCALAPPDATA%\frog-devland\frog-devland.log`.
- Developers: `--instance <name>` runs a fully separate copy (its own folders, MCP port and names), see [`scripts/run-dev.ps1`](./scripts/run-dev.ps1).

## Production

Releases are built by GitHub Actions ([`release.yml`](./.github/workflows/release.yml)) on every `v*` tag: lint, tests, release build, then a `.zip` with the four executables and its checksum are attached to the release.

```bash
git tag v1.0.0 && git push origin v1.0.0
```

Or build locally (Rust 1.88 or above, MSVC):

```bash
cargo build --release -p frog-devland -p frog-statusline -p frog-swamp-hook -p frog-mcp-bridge
```

Visual regression check (captures every island with fixed data, light and dark, and compares with a local baseline): `scripts/visual-check.ps1`.

## Architecture

- **App** (`app/frog-devland`): window lifecycle, islands, theme, hotkeys, config hot-reload, setup window.
- **Win** (`crates/frog-devland-win`): the only crate with `unsafe` / FFI (Win32, DWM, WinRT, WinHTTP), every block with a `// SAFETY:` note.
- **Config** (`crates/frog-devland-config`), **i18n** (`crates/frog-devland-i18n`), **environment detection** (`crates/frog-devland-env`), **agents** (`crates/agents`), **UI kit** (`crates/frog-devland-ui`).
- **Modules** (`crates/modules/*`): `nilo` (the Dev island), `tasks` (Task Land), `claude` (Agent Land), `swamp` (Swamp Land), `setup` (setup window).
- Helper binaries: `frog-statusline`, `frog-swamp-hook`, `frog-mcp-bridge`.
- `vendor/iced_wgpu` carries a small patch for DX12 + DirectComposition transparency ([`DEVLAND_PATCH.md`](./vendor/iced_wgpu/DEVLAND_PATCH.md)).
- `vendor/iced_tiny_skia` carries a one-line fix for scroll trails of edge-to-edge glyphs ([`DEVLAND_PATCH.md`](./vendor/iced_tiny_skia/DEVLAND_PATCH.md)).
- Details in [`ARCHITECTURE.md`](./ARCHITECTURE.md), [`MODULES.md`](./MODULES.md), each crate's `SUMMARY.md`, the ADRs in [`docs/adr`](./docs/adr) and the [`CHANGELOG.md`](./CHANGELOG.md).

## Tools

This application uses the following open-source packages:

##### Core ones.

- [Rust](https://www.rust-lang.org/) (Systems programming language)
- [iced](https://iced.rs/) (Cross-platform GUI library; tiny-skia CPU renderer, optional wgpu)
- [windows-rs](https://github.com/microsoft/windows-rs) (Win32 / WinRT bindings)

##### Data.

- [serde](https://serde.rs/), [toml](https://github.com/toml-rs/toml) and [toml_edit](https://github.com/toml-rs/toml) (Config parsing and comment-preserving edits)
- [serde_json](https://github.com/serde-rs/json) (Agent and Windows Terminal settings)
- [notify](https://github.com/notify-rs/notify) (Config hot-reload)
- [tiny_http](https://github.com/tiny-http/tiny-http) (Local MCP server)

##### Code formatter, and other environment development tools.

- [Clippy](https://github.com/rust-lang/rust-clippy) (Rust [linter](https://sourcelevel.io/blog/what-is-a-linter-and-why-your-team-should-use-it)), run with `-D warnings`
- Review agents in [`.claude/agents`](./.claude/agents) (security, performance, docs, visual, portability)

## Author

**made by niloodev | Ezequiel Nilo**

Distributed under the **MIT** license. See [`LICENSE`](./LICENSE) for more details.

**ANY TIPS OR FEEDBACK IS HIGHLY APPRECIATED! 🐸**

---
