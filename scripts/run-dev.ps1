# Sobe uma instancia de teste do Frog Devland (padrao: "dev") AO LADO da instalada, sem tocar nela.
# Uso: .\scripts\run-dev.ps1 [-Instance dev] [-Release] [-NoBuild] [-FromMyConfig] [-Features debug-shot] [-Stop]
#   -FromMyConfig: copia config.toml/theme.toml da instancia padrao (%APPDATA%\frog-devland) para a de teste
#                  (so leitura da original; serve para testar a migracao). O app troca a porta 7457
#                  por 7458 na instancia de teste.
#   -Stop: encerra so a instancia de teste (pelo caminho do exe), nunca a padrao.
# Os exes vao para target\devinst\<instancia>\ (frog-devland-<instancia>.exe + frog-statusline.exe +
# frog-swamp-hook.exe, que precisam ficar juntos). Dados: %APPDATA%\frog-devland-<instancia>,
# %LOCALAPPDATA%\frog-devland-<instancia>, lar %USERPROFILE%\.frog-devland-<instancia>\swamp.
param(
    [string]$Instance = "dev",
    [switch]$Release,
    [switch]$NoBuild,
    [switch]$FromMyConfig,
    [string]$Features = "",
    [switch]$Stop
)
$ErrorActionPreference = "Stop"
if ($Instance -notmatch '^[a-z][a-z0-9-]{0,15}$') { throw "instancia invalida: $Instance" }
$root = Resolve-Path "$PSScriptRoot\.."
$app = "frog-devland-$Instance"
$bin = Join-Path $root "target\devinst\$Instance"
$exe = Join-Path $bin "$app.exe"

# Encerra so o processo cujo exe e o da instancia de teste.
Get-Process -Name $app -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | ForEach-Object {
    Stop-Process -Id $_.Id -Force
    Start-Sleep -Milliseconds 500
}
if ($Stop) { return }

if (-not $NoBuild) {
    $cargoArgs = @("build", "-p", "frog-devland", "-p", "frog-statusline", "-p", "frog-swamp-hook", "-p", "frog-mcp-bridge")
    if ($Release) { $cargoArgs += "--release" }
    if ($Features) { $cargoArgs += @("--features", $Features) }
    # O cargo escreve o progresso no stderr: no PS 5.1 isso viraria erro com "Stop".
    $ErrorActionPreference = "Continue"
    & cargo @cargoArgs 2>&1 | ForEach-Object { "$_" }
    $ErrorActionPreference = "Stop"
    if ($LASTEXITCODE -ne 0) { throw "build falhou" }
}
$buildProfile = if ($Release) { "release" } else { "debug" }
$target = Join-Path $root "target\$buildProfile"
New-Item -ItemType Directory -Force $bin | Out-Null
Copy-Item (Join-Path $target "frog-devland.exe") $exe -Force
Copy-Item (Join-Path $target "frog-statusline.exe") $bin -Force
Copy-Item (Join-Path $target "frog-swamp-hook.exe") $bin -Force
if (Test-Path (Join-Path $target "frog-mcp-bridge.exe")) { Copy-Item (Join-Path $target "frog-mcp-bridge.exe") $bin -Force }

$cfg = Join-Path $env:APPDATA $app
if ($FromMyConfig) {
    $mine = Join-Path $env:APPDATA "frog-devland"
    New-Item -ItemType Directory -Force $cfg | Out-Null
    foreach ($f in "config.toml", "theme.toml") {
        if (Test-Path (Join-Path $mine $f)) { Copy-Item (Join-Path $mine $f) (Join-Path $cfg $f) -Force }
    }
}
Start-Process -FilePath $exe -ArgumentList "--instance", $Instance -WorkingDirectory $bin
Write-Output "instancia '$Instance' iniciada: $exe (config em $cfg)"
