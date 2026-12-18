# Regressao visual: captura o roteiro de todas as ilhas com dados fixos e compara com a base.
# Uso: .\scripts\visual-check.ps1 [-Update] [-NoBuild] [-Scenarios base,en,pseudo] [-Themes dark,light]
#   -Update: grava a captura como nova base (target\visual\baseline). Sem ele, compara e gera
#            target\visual\diff\report.html; sai com 1 se algo mudou.
# Cenarios (lista completa em tests\visual\README.md): base, en, pseudo, setup, no-wsl, docker-win, no-docker, no-wt.
# Roda como instancia "vcheck" (nao precisa parar o Frog Devland). As ilhas aparecem por ~20 s por tema.
param(
    [switch]$Update,
    [switch]$NoBuild,
    [string[]]$Scenarios = @("base"),
    [string[]]$Themes = @("dark", "light"),
    [int]$TimeoutSec = 180
)
$ErrorActionPreference = "Stop"
$root = Resolve-Path "$PSScriptRoot\.."
$vis = Join-Path $root "target\visual"
$runDir = if ($Update) { Join-Path $vis "baseline" } else { Join-Path $vis "current" }
if (-not $NoBuild) {
    $ErrorActionPreference = "Continue"
    & cargo build -p frog-devland --features debug-shot 2>&1 | ForEach-Object { "$_" } | Select-Object -Last 2
    if ($LASTEXITCODE -ne 0) { throw "build do app falhou" }
    & cargo build -p visual-diff 2>&1 | ForEach-Object { "$_" } | Select-Object -Last 1
    if ($LASTEXITCODE -ne 0) { throw "build do visual-diff falhou" }
    $ErrorActionPreference = "Stop"
}
# Pasta de saida do cargo (respeita CARGO_TARGET_DIR / build.target-dir).
$targetDir = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).target_directory
$exe = Join-Path $targetDir "debug\frog-devland.exe"
if (Test-Path $runDir) { Remove-Item $runDir -Recurse -Force }
foreach ($scenario in $Scenarios) {
    foreach ($theme in $Themes) {
        $tag = "$scenario-$theme"
        $cfg = Join-Path $vis "cfg-$tag"
        $out = Join-Path $runDir $tag
        New-Item -ItemType Directory -Force $cfg, $out | Out-Null
        Get-ChildItem $cfg -Recurse -Force | Remove-Item -Recurse -Force
        Copy-Item (Join-Path $root "tests\visual\config.toml") (Join-Path $cfg "config.toml")
        $t = [IO.File]::ReadAllText((Join-Path $root "tests\visual\theme.toml")) -replace "__MODE__", $theme
        [IO.File]::WriteAllText((Join-Path $cfg "theme.toml"), $t, (New-Object Text.UTF8Encoding $false))
        $env:DEVLAND_DEBUG_SHOT = $out
        $env:DEVLAND_FIXTURE = $scenario
        $env:DEVLAND_RENDERER = "cpu"
        $p = Start-Process -FilePath $exe -ArgumentList "--instance", "vcheck", "--config", "`"$cfg`"" -PassThru -WindowStyle Hidden
        Remove-Item Env:\DEVLAND_DEBUG_SHOT, Env:\DEVLAND_FIXTURE, Env:\DEVLAND_RENDERER
        if (-not $p.WaitForExit($TimeoutSec * 1000)) { Stop-Process -Id $p.Id -Force; throw "$tag passou de $TimeoutSec s" }
        $n = (Get-ChildItem $out -Filter *.bmp).Count
        Write-Output "$tag : $n capturas"
    }
}
if ($Update) { Write-Output "base gravada em $runDir"; return }
& (Join-Path $targetDir "debug\visual-diff.exe") (Join-Path $vis "baseline") $runDir (Join-Path $vis "diff")
exit $LASTEXITCODE
