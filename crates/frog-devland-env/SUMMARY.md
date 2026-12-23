# frog-devland-env — resumo
O que existe nesta máquina e as regras do `auto` da config. Sem `unsafe` (registro e pastas pelo `frog-devland-win`).

| Item | Forma | Nota |
|---|---|---|
| `detect() -> Env` | bloqueia | distros do WSL pelo registro (nunca liga o WSL; as de motor de container ficam em `engine_distros`), `containers` = `(Engine, exe)` do Windows (`docker.exe`, `podman.exe`, `nerdctl.exe`; Rancher com containerd = `nerdctl`), `wt.exe`, shells (`Shell{kind: ShellKind, exe}`: `pwsh`, Windows PowerShell, Git Bash, MSYS2, Cygwin), `editors` (`Editor{kind, exe}`: VS Code, Insiders, IDEs do JetBrains; várias versões = a mais nova), agentes (`claude`, `codex`, `copilot`, `antigravity`, `opencode`) |
| `Env::{has_wsl, default_distro}` | puros | sem distro do usuário = sem WSL; padrão = a marcada no registro (`DefaultDistribution`) ou a 1ª |
| `docker_backend(cfg, containers, wsl) -> Docker::{Windows(engine, exe), Wsl, Off}` | puro | `auto`: o `docker.exe` do Windows, senão o Docker do WSL, senão o Podman ou o nerdctl do Windows |
| `EditorKind::{key, from_key, name, is_vscode}`, `JETBRAINS` | puros | chave de `[dev] editor` ↔ nome; só o VS Code entende `vscode-remote://` |
| `Engine::name`, `rancher_containerd(json)`, `in_rancher(exe)`, `has_rancher_distro()` | puros (o último lê o registro) | o `nerdctl.exe` do Rancher é um `wsl -d rancher-desktop`: só chamar com ela rodando (`docker::Cmd::awake`) |
| `wsl_on(cfg, distros)` / `terminal(cfg, wt) -> Terminal::{Wt(exe), Console}` | puros | sem distro = sem WSL; sem WT = console |
| `local_path(p)` | puro | caminho absoluto de unidade local (`C:\…`), sem UNC, dispositivo nem `..`; a regra única do app (Dev, agentes, assistente) |
| `claude_exe` | bloqueia | PATH (só entradas locais), `~\.local\bin` (instalador nativo), links do WinGet, `~/.local/bin` do MSYS2 |
| `codex_exe` | bloqueia | PATH, links do WinGet, o `.exe` do pacote npm `@openai/codex` (nunca o `.cmd`: precisaria de `cmd /c`) |
| `copilot_exe`, `antigravity_exe` (`agy.exe`), `opencode_exe` | bloqueia | PATH (o do processo e o do registro; sem o lançador `copilot-shim` do VS Code), links do WinGet, pasta do instalador e o `.exe` do pacote npm |
| `msys2_root` | bloqueia | `InstallLocation` do desinstalador ou `<unidade do sistema>\msys64` |
