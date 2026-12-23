# updater — resumo
Atualização do app (ADR 0008). Sem UI e sem `unsafe` (criptografia, rede e eventos em `frog-devland-win`). Tudo bloqueia: rodar fora da UI.

| Item | API | Nota |
|---|---|---|
| `lib` | `app_dir()`, `FILES` (os 4 exes), `MAX_FILE`, `root()` (`%LOCALAPPDATA%\<app>\update`), `can_self_update() -> Result<pasta, Blocked::{Winget, NotInstalled, ReadOnly}>` | sem chave pública = `NotInstalled` |
| `manifest` | `Release::verified(json, sig, chave)`, `newer`, `public_key` (`update-key.hex`) | nada é lido antes da assinatura; só `X.Y.Z`, só este app e x64, exatamente os 4 exes |
| `stage` | `Source::GitHub(repo)`, `check`, `download`, `staged`, `failed`, `clean`, `Staged::{load, verify, bin}` | `update\<versão>\{update.json, update.json.sig, bin\}`; a pasta só ganha o nome final depois de conferida |
| `swap` | `recover(root, pasta, versão)`, `interrupted`, `sweep`, `writable` | `.new`/`.old` na pasta do app; o principal é o último a trocar; marcadores em `update\`: `trying` (troca em curso: versão, pasta e `back` se é para voltar; fica até a volta terminar), `tries` (falhas de disco, 3 = desiste), `failed` (não tentar de novo) |
| `applier` | `is_applier`, `run_applier`, `hand_over`, `own_args`, `APPLY_ARG`, `UPDATED_ARG`, `SKIP_ARG` | `--apply-update <pid> <aviso> <pasta> [args]` é contrato entre versões: a antiga chama a nova |

## Invariantes
- Nada do manifesto é lido antes da assinatura; só versão maior que a atual.
- Exes conferidos no preparo, antes de abrir o aplicador e já na pasta final.
- Em nenhum instante a pasta fica sem `frog-devland.exe`; versão que não abriu não é tentada de novo.

Feature `test-source` (só `scripts/test-update.ps1`): origem numa pasta e chave por `DEVLAND_UPDATE_KEY`; não compila em release.
