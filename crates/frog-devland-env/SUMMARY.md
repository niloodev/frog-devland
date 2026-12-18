# frog-devland-env — resumo
O que existe nesta máquina e as regras do `auto` da config. Sem `unsafe` (registro e pastas pelo `frog-devland-win`).

| Item | Forma | Nota |
|---|---|---|
| `detect() -> Env` | bloqueia | distros do WSL pelo registro (nunca liga o WSL; as de motor de container ficam em `engine_distros`), `docker.exe`, `wt.exe`, shells (`Shell{kind: ShellKind, exe}`: `pwsh`, Windows PowerShell, Git Bash, MSYS2), VS Code, `claude.exe`, `codex.exe` |
| `Env::{has_wsl, default_distro}` | puros | sem distro do usuário = sem WSL; padrão = a marcada no registro (`DefaultDistribution`) ou a 1ª |
| `docker_backend(cfg, docker_windows, wsl) -> Docker::{Windows(exe), Wsl, Off}` | puro | `auto`: o do Windows se houver, senão o do WSL, senão nada |
| `wsl_on(cfg, distros)` / `terminal(cfg, wt) -> Terminal::{Wt(exe), Console}` | puros | sem distro = sem WSL; sem WT = console |
| `local_path(p)` | puro | caminho absoluto de unidade local (`C:\…`), sem UNC, dispositivo nem `..`; a regra única do app (Dev, agentes, assistente) |
| `claude_exe` | bloqueia | PATH (só entradas locais), `~\.local\bin` (instalador nativo), links do WinGet, `~/.local/bin` do MSYS2 |
| `codex_exe` | bloqueia | PATH, links do WinGet, o `.exe` do pacote npm `@openai/codex` (nunca o `.cmd`: precisaria de `cmd /c`) |
| `msys2_root` | bloqueia | `InstallLocation` do desinstalador ou `<unidade do sistema>\msys64` |
