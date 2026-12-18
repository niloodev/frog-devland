# frog-devland-env — resumo
O que existe nesta máquina e as regras do `auto` da config. Sem `unsafe` (registro e pastas pelo `frog-devland-win`).

| Item | Forma | Nota |
|---|---|---|
| `detect() -> Env` | bloqueia | distros do WSL pelo registro (nunca liga o WSL; as de motor de container ficam em `engine_distros`), `docker.exe`, `wt.exe`, shells (`pwsh`, Windows PowerShell, Git Bash, MSYS2), VS Code, `claude.exe`, `codex.exe` |
| `docker_backend(cfg, docker_windows, wsl)` | puro | `auto`: o do Windows se houver, senão o do WSL, senão nada |
| `wsl_on(cfg, distros)` / `terminal(cfg, wt)` | puros | sem distro = sem WSL; sem WT = console |
| `claude_exe` / `codex_exe` / `msys2_root` | bloqueiam | PATH local, instalador nativo, WinGet, npm (o `.exe` do pacote, nunca o `.cmd`) e o `~/.local/bin` do MSYS2 |
