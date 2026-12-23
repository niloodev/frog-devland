# Regressao visual: captura o roteiro de todas as ilhas com dados fixos e compara com a base.
# Uso: .\scripts\visual-check.ps1 [-Update] [-NoBuild] [-Scenarios base,en,pseudo] [-Themes dark,light] [-Jobs 4]
#   -Update: grava a captura como nova base (target\visual\baseline). Sem ele, compara e gera
#            target\visual\diff\report.html; sai com 1 se algo mudou.
# Cenarios (lista completa em tests\visual\README.md): base, en, pseudo, setup, update, update-failed, update-winget, no-wsl, docker-win, no-docker, no-wt, podman.
# Roda como instancias "vcheck-N", -Jobs por vez (nao precisa parar o Frog Devland). As ilhas aparecem por ~50 s por leva.
param(
    [switch]$Update,
    [switch]$NoBuild,
    [string[]]$Scenarios = @("base"),
    [string[]]$Themes = @("dark", "light"),
    [int]$TimeoutSec = 180,
    [int]$Jobs = 4
)
$ErrorActionPreference = "Stop"
$root = Resolve-Path "$PSScriptRoot\.."
$vis = Join-Path $root "target\visual"
$runDir = if ($Update) { Join-Path $vis "baseline" } else { Join-Path $vis "current" }
if (-not $NoBuild) {
    $ErrorActionPreference = "Continue"
    & cargo build -p frog-devland --features debug-shot 2>&1 | ForEach-Object { "$_" } | Select-Object -Last 2
    if ($LASTEXITCODE -ne 0) { throw "build do app falhou" }
    & cargo build --release -p visual-diff 2>&1 | ForEach-Object { "$_" } | Select-Object -Last 1
    if ($LASTEXITCODE -ne 0) { throw "build do visual-diff falhou" }
    $ErrorActionPreference = "Stop"
}
# Pasta de saida do cargo (respeita CARGO_TARGET_DIR / build.target-dir).
$targetDir = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).target_directory
$exe = Join-Path $targetDir "debug\frog-devland.exe"
if (Test-Path $runDir) { Remove-Item $runDir -Recurse -Force }
$runs = foreach ($scenario in $Scenarios) { foreach ($theme in $Themes) { [pscustomobject]@{ Scenario = $scenario; Theme = $theme; Tag = "$scenario-$theme" } } }
$live = New-Object Collections.ArrayList
function Wait-Run { # Espera a mais antiga da leva.
    $r = $live[0]; $live.RemoveAt(0)
    if (-not $r.P.WaitForExit($TimeoutSec * 1000)) { @($r) + $live | ForEach-Object { try { Stop-Process -Id $_.P.Id -Force } catch {} }; throw "$($r.Tag) passou de $TimeoutSec s" }
    Write-Output "$($r.Tag) : $((Get-ChildItem $r.Out -Filter *.bmp).Count) capturas"
}
$i = 0
foreach ($r in $runs) {
    if ($live.Count -ge $Jobs) { Wait-Run }
    $cfg = Join-Path $vis "cfg-$($r.Tag)"
    $out = Join-Path $runDir $r.Tag
    New-Item -ItemType Directory -Force $cfg, $out | Out-Null
    Get-ChildItem $cfg -Recurse -Force | Remove-Item -Recurse -Force
    Copy-Item (Join-Path $root "tests\visual\config.toml") (Join-Path $cfg "config.toml")
    $t = [IO.File]::ReadAllText((Join-Path $root "tests\visual\theme.toml")) -replace "__MODE__", $r.Theme
    [IO.File]::WriteAllText((Join-Path $cfg "theme.toml"), $t, (New-Object Text.UTF8Encoding $false))
    $env:DEVLAND_DEBUG_SHOT = $out
    $env:DEVLAND_FIXTURE = $r.Scenario
    $env:DEVLAND_RENDERER = "cpu"
    # Cada uma com a sua instancia: o mutex e as pastas sao por nome.
    $p = Start-Process -FilePath $exe -ArgumentList "--instance", "vcheck-$($i % $Jobs)", "--config", "`"$cfg`"" -PassThru -WindowStyle Hidden
    Remove-Item Env:\DEVLAND_DEBUG_SHOT, Env:\DEVLAND_FIXTURE, Env:\DEVLAND_RENDERER
    [void]$live.Add([pscustomobject]@{ Tag = $r.Tag; Out = $out; P = $p }); $i++
}
while ($live.Count) { Wait-Run }
# O registro do toast que cada instancia de teste deixa.
0..($Jobs - 1) | ForEach-Object { Remove-Item "HKCU:\Software\Classes\AppUserModelId\FrogDevland.Ilhas.vcheck-$_" -Recurse -ErrorAction SilentlyContinue }
if ($Update) { Write-Output "base gravada em $runDir"; return }
& (Join-Path $targetDir "release\visual-diff.exe") (Join-Path $vis "baseline") $runDir (Join-Path $vis "diff")
exit $LASTEXITCODE

