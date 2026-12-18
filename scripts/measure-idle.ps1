# Mede RAM/CPU em idle do frog-devland (e CPU do dwm.exe no mesmo intervalo).
# Uso: .\scripts\measure-idle.ps1 [-Renderer cpu|gpu] (padrão: cpu = tiny-skia, o do app) [-Seconds 60] [-Config <dir>]
# Sem -Config: copia config/*.example.toml para %TEMP%\devland-measure. Roda como instância "measure" (não precisa parar o Frog Devland).
param(
    [string]$Renderer = "cpu",
    [string]$Config = "",
    [int]$Seconds = 60,
    [string]$Exe = "$PSScriptRoot\..\target\release\frog-devland.exe"
)
if (-not $Config) {
    $Config = Join-Path $env:TEMP "devland-measure"
    New-Item -ItemType Directory -Force $Config | Out-Null
    $cfg = (Get-Content "$PSScriptRoot\..\config\config.example.toml" -Raw) -replace '(?m)^visible = false\r?\n', '' -replace '(?m)^port = 7457', 'port = 7459' -replace '(?m)^setup = 0', 'setup = 1'
    Set-Content "$Config\config.toml" $cfg -NoNewline -Encoding utf8
    Copy-Item "$PSScriptRoot\..\config\theme.example.toml" "$Config\theme.toml" -Force
}
$surfaces = (Select-String -Path "$Config\config.toml" -Pattern '^\[\[island\]\]').Count `
    - (Select-String -Path "$Config\config.toml" -Pattern '^visible = false').Count
$env:DEVLAND_RENDERER = $Renderer
$p = Start-Process -FilePath $Exe -ArgumentList "--instance", "measure", "--config", "`"$Config`"" -PassThru
Remove-Item Env:\DEVLAND_RENDERER
try {
    Start-Sleep -Seconds 5                      # aquecimento
    $dwm = Get-Process dwm | Select-Object -First 1
    $p.Refresh(); $cpu0 = $p.TotalProcessorTime; $dwm0 = $dwm.TotalProcessorTime
    Start-Sleep -Seconds $Seconds
    $p.Refresh(); $dwm.Refresh()
    $den = $Seconds * 10 * [Environment]::ProcessorCount
    [pscustomobject]@{
        Renderer     = $Renderer
        Surfaces     = $surfaces
        PrivateMB    = [math]::Round($p.PrivateMemorySize64 / 1MB, 1)
        WorkingSetMB = [math]::Round($p.WorkingSet64 / 1MB, 1)
        PeakWSMB     = [math]::Round($p.PeakWorkingSet64 / 1MB, 1)
        CpuPct       = [math]::Round(($p.TotalProcessorTime - $cpu0).TotalMilliseconds / $den, 3)
        DwmCpuPct    = [math]::Round(($dwm.TotalProcessorTime - $dwm0).TotalMilliseconds / $den, 3)
        Threads      = $p.Threads.Count
    }
} finally {
    Stop-Process -Id $p.Id -ErrorAction SilentlyContinue
}
