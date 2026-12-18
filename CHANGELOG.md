# Changelog

## 1.1.0

The Wooglet becomes a hand puppet.

### Wooglet
- **New look**: a pixel-art hand puppet on a pink lily-pad stage, with shaded felt, the logo eyes and a hinged mouth that opens once per syllable; the pond follows the "Noite no Nilo" wallpaper and fades out toward the island edge.
- **13 moods**, acted with the eye shape, a ventriloquist mouth that always keeps its size, the hands on the stage and effects colored by meaning (red for anger, water-blue for tears and sweat).
- **One "working" animation** for every tool: switching tools no longer flickers between animations. Each state has short enter and exit transitions, and a state shorter than 400 ms doesn't show at all.
- **Breathes** when still (for 2 minutes after the last activity, then rests); goes to sleep by sinking behind the stage and resurfacing as the logo eyes in the water.
- **Petting is spammable**: every click restarts the pat and releases more hearts.
- Short islands get a compact scene and narrow ones smaller pixels, so the chat always has room.

### Changed
- Light theme: higher-contrast greens and solid pond lines in the Swamp Land scene.

## 1.0.0

Frog Devland stops assuming one particular PC and works on any Windows 11 developer machine.

### Added
- **Setup assistant** on first run (language, detected environment, project folders, AI agents, islands, update notice) and **Review settings** in Options, with Repair integrations, Remove integrations and Export diagnostics (anonymized). Nothing is written until you press Apply.
- **English** interface next to Portuguese (Brazil); `language = "auto"` follows Windows.
- **Environment detection**: WSL distros (from the registry, never starting WSL), Docker on Windows or inside WSL, Windows Terminal, PowerShell 7, Git Bash, MSYS2, VS Code, Claude Code and Codex.
- **Codex CLI** support: MCP registration, `/tarefas` skill, sessions and rate limits in the agents island (Windows sessions only), resume.
- **Agent Land**: the Claude Land island now shows every supported agent.
- **MCP token** (new installs) and `frog-mcp-bridge.exe` so agents inside WSL reach the Windows MCP server without mirrored networking (register it by hand in the WSL agent, e.g. `claude mcp add frog-devland -- /mnt/c/<app folder>/frog-mcp-bridge.exe`).
- Opt-in **new-version notice** (one HTTPS request at startup, off by default).
- `--instance <name>` for fully isolated test copies; `scripts/run-dev.ps1`, `scripts/guard.ps1`.
- Deterministic **visual regression** checks (`scripts/visual-check.ps1`, fixed-data captures in light/dark, English and pseudo-locale).

### Changed
- Config format v2: `[dev]` (was `[nilo]`), `module = "dev"`/`"agents"`, `[agents]`, `[swamp]`, `language`, `setup`, `updates`, `[mcp] token`, `[dev] wsl/docker/terminal`. Unknown keys and values are warnings, not errors.
- `[dev] distro` empty = WSL default distro.
- `projects` accepts `\\wsl.localhost\…` (and `\\wsl$\…`).
- `[swamp] home` is honored (inside your user folder).
- The 0.7.x config is migrated once on startup and kept as `config.toml.antes-v1`.
- New installs keep the Wooglet home in `%USERPROFILE%\.frog-devland\swamp` (existing homes stay where they are).
- Logs and data folders are resolved through Windows Known Folders.

### Fixed
- A test instance can no longer take over the installed instance's status line, autostart entry or MCP registration.
- The status line installed by the app no longer replaces another program's line without asking.
- Without Android Studio, SDK or emulators, the Android cards are hidden instead of showing "not found".
- Scrolling no longer leaves a thin light line behind edge-to-edge icons (Task Land checklist).
- The setup window shows the app icon.

### Wooglet
- Livelier when idle: blinks, looks around, catches flies and ribbits more often (still sleepy after 10 quiet minutes).
- Chat messages are selectable like regular text (drag, double-click, Ctrl+A, Ctrl+C), with light Markdown formatting. Links show their address in parentheses (they don't open on click).
