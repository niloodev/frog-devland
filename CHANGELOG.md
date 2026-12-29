# Changelog

## 1.4.0

Name your sessions, and a Wooglet that no longer gets stuck after a nap.

### Agent Land
- **Rename sessions**: the pencil on each row turns the title into a field. Enter saves, Esc cancels and an empty name brings the original title back. Pin a session to keep it at the top.
- **The name goes to Claude Code** when you resume the session from the island, on Windows and in WSL. Names you give with `/rename` show up in the island too: the most recent one wins. For Codex, Copilot and opencode, the name stays in the island.
- The time now comes before the model, so a narrow island cuts the model instead of the time.

### Task Land
- **Esc cancels** when you edit a board or column name, a title or a checklist item (it used to save). Enter and clicking outside still save. The description still saves on Esc.

### Wooglet
- **The chat no longer freezes after he sleeps**: sleeping with an approval on screen, or writing while he saved the diary, left the conversation stuck until *New conversation*.
- **What was left unanswered stays in the chat**: after 20 minutes waiting for you, he sleeps and the chat shows the command, question or plan he dropped.
- **Queued messages wait for you**: they go when you wake him up, reopen the session or write again. A message that got no reply before a crash goes back to the queue.
- Text written instead of approving a card, *Compact* and *Save to diary* are sent only once.
- A message sent right after opening the app continues today's conversation, and *New conversation* holds even if you restart the app right away.
- If Claude Code no longer has today's conversation, he starts a new one with the same message.

### Fixed
- Clicking a text field in one island while typing in another moves the keyboard to it at once.

## 1.3.0

### Updates
- **The app can update itself** (off by default). *Automatic* downloads the new version from GitHub, checks its signature and asks to restart; without a click, it switches the next time the app opens. If the new version doesn't open, the previous one comes back by itself. *Notify* only tells you, and downloads when you ask. Choose in the assistant or in Dev › Options › General. If you already had the notice on, you stay on *Notify*.
- Going from 1.2.x to 1.3.0 is still by hand; the next versions can come through the app.

### WSL
- **Codex sessions from WSL** show up in Agent Land, with Resume, next to the Claude Code ones.
- **The assistant registers the MCP bridge** in the Claude Code and Codex installed inside the distro (Review settings › AI agents), saves a copy of their config first, and removes it with "Remove integrations". A server of yours with the same name is left alone. This needs the distro running: the app never starts WSL.
- A bridge that is already registered follows the app to a new folder.

### English
- **With the app in English, everything that goes to the AI is in English too**: the Wooglet's persona, house rules and memory hooks, the `/tarefas` and `/limpeza-pc` skills and the MCP tools. The Wooglet changes language in its next conversation.
- **Your edits to an installed skill are kept**: the new version goes to `SKILL.md.novo` next to it, and "Remove integrations" keeps your copy as `SKILL.md.bak`.

### Your tools
- **Podman and Rancher Desktop** work in the Docker tab, not just Docker. If you also have a WSL distro, *Automatic* uses Docker in WSL before Podman or nerdctl: to use those, choose *Windows* in Review settings.
- **Default editor**: open projects with VS Code, VS Code Insiders or a JetBrains IDE (Dev › Options › Folders, when there is more than one).
- **Cygwin** gets a shortcut, next to MSYS2 or Git Bash.
- **Package caches** in Cleanup: npm/Yarn/uv/pip (one row; they used to be part of *Caches*), pnpm, Gradle, NuGet and cargo, each row with its own hold-to-delete. Only the ones on your machine show up. Gradle and cargo are refused while in use (an open build or editor), and a package in use stays whole. In the MCP tool `devland_get_cleanup`, npm/Yarn/uv/pip moved from `caches_gib` to `package_caches_gib`.

### AI agents
- **Copilot CLI, Antigravity (`agy`) and opencode**, next to Claude Code and Codex: the assistant registers the MCP server and installs the `/tarefas` skill (one copy in `~/.agents/skills`, shared with Codex); Dev › Options registers the MCP server too. Their config file is copied first.
- **Copilot and opencode sessions** show up in Agent Land, with Resume. Antigravity only lists its sessions after sign-in, so they are not there yet.
- Dev › Options now shows which agents already have the MCP server registered. "Remove integrations" says why when it could not remove one.
- Codex installed with npm is found again (its package changed where the program lives).

### Wooglet
- **Ctrl+click opens links** in what the Wooglet (or you) said, in the browser. A plain click still just selects.

## 1.2.3

Updating no longer breaks the Agent Land.

### Fixed
- **New version in a new folder**: when it opens, the app points its own Claude Code status line (Windows and, with the distro running, WSL) and *Start with Windows* to the folder it is running from. Before, deleting the old version's folder silently stopped the limits and session data, and the app no longer started with Windows. Only entries that were already ours change, and `settings.json` is backed up first. WSL is checked when the app opens. If you registered `frog-mcp-bridge.exe` inside WSL by hand, register it again with the new folder.

## 1.2.2

The Wooglet finishes its sentences.

### Fixed
- **Speech between commands is no longer cut**: what the Wooglet says before running a tool shows in full as soon as it is said, instead of stopping mid-word until the whole turn ended. The same goes for a sentence interrupted by the session closing.

## 1.2.1

Closing the app no longer leaves its Docker watcher running, and a stuck WSL no longer holds up the Agent Land.

### Fixed
- **No more orphan `docker events`**: the Docker watcher (both `wsl.exe` processes) ends with the app, even when it is killed from Task Manager, so WSL is no longer kept awake and the old version's folder can be deleted.
- Programs started by the app (emulators, consoles, background commands) no longer run inside the app folder, which also kept it locked.
- **Register again** (Options › Agents) stays on one line; on narrow islands the result becomes an icon with a tooltip, and a long error no longer pushes the button out. "Turn on" in English no longer wraps either.
- A stuck WSL no longer blocks the session list: the quick WSL queries give up after 5 seconds, and the container list after 30. Commands that hit their time limit now end with all their child processes.

## 1.2.0

A tiny Wooglet, and Task Land tasks you can call by name.

### Wooglet
- **The Wooglet is tiny now**: the scene draws at half the size (3 DIP per pixel, 2 on narrow islands); the sprite itself is unchanged.
- **Petting hearts are `<3` text** in the cheek pink, on trails that no longer run into each other when you spam pets.
- The pond fades out more toward the island edge, so it doesn't outweigh the smaller frog.

### Task Land
- **Task keys**: every task gets a short key (`F-1`, `F-2`…) shown on the card and in the panel header (click to copy). Existing tasks are numbered in the order they were created. MCP tools accept the key wherever they take a task, and return it.
- **Archive done tasks**: from the panel or with "Archive all" on the done column. Each one becomes a Markdown file in `tasks\arquivadas` (open it from the board menu, "Open archived"); MCP: `tasks_archive_task` and `archive_dir`.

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
