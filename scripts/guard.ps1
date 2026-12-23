# Confere que um teste nao mexeu nos arquivos do usuario (instancia padrao e configs de terceiros).
# Uso: .\scripts\guard.ps1 -Snapshot <arquivo.json>   (antes)   |   .\scripts\guard.ps1 -Compare <arquivo.json>  (depois)
# Guarda hash + tamanho + data de cada arquivo (sem conteudo) e o valor do Run e do AUMID no HKCU.
param([string]$Snapshot = "", [string]$Compare = "")
$ErrorActionPreference = "Stop"
$home_ = $env:USERPROFILE
$roots = @(
    (Join-Path $env:APPDATA "frog-devland"),
    (Join-Path $env:LOCALAPPDATA "frog-devland"),
    (Join-Path $home_ "swamp"),
    (Join-Path $home_ ".frog-devland\swamp"),
    (Join-Path $home_ ".claude\skills"),
    (Join-Path $home_ ".agents\skills")
)
$files = @(
    (Join-Path $home_ ".claude.json"),
    (Join-Path $home_ ".claude\settings.json"),
    (Join-Path $home_ ".codex\config.toml"),
    (Join-Path $home_ ".copilot\mcp-config.json"),
    (Join-Path $home_ ".gemini\config\mcp_config.json"),
    (Join-Path $home_ ".config\opencode\opencode.json"),
    (Join-Path $home_ ".config\opencode\opencode.jsonc")
)
function Get-State {
    $out = [ordered]@{}
    foreach ($r in $roots) {
        if (Test-Path $r) {
            # O que a propria instancia padrao (rodando) grava sozinha fica de fora: log, status da status
            # line, indice/avisos da Claude Land, sessao do Wooglet e as tarefas (editadas pelo MCP).
            $live = @("frog-devland.log", "status.json", "alerts.json", "index.json", "sessao.json", "tasks.json")
            Get-ChildItem $r -Recurse -File -Force -ErrorAction SilentlyContinue |
                Where-Object { $live -notcontains $_.Name -and $_.FullName -notmatch '\\(projects|memoria|tasks\\img)\\' } |
                ForEach-Object { $out[$_.FullName] = (Get-FileHash $_.FullName -Algorithm SHA256).Hash }
        }
    }
    foreach ($f in $files) {
        # ~/.claude.json muda a cada sessao do Claude Code: confere so as chaves do MCP.
        if (Test-Path $f) {
            if ($f -like "*.claude.json") {
                # Sem ConvertFrom-Json: o PS 5.1 recusa chaves que so diferem na caixa (pastas C:/ e c:/).
                $t = [IO.File]::ReadAllText($f)
                $m = [regex]::Matches($t, '"frog-devland[a-z0-9-]*"\s*:\s*\{[^}]*\}') | ForEach-Object { $_.Value -replace '\s', '' }
                $out[$f + "#frog-devland"] = (@($m) | Sort-Object) -join "|"
            } else {
                $out[$f] = (Get-FileHash $f -Algorithm SHA256).Hash
            }
        }
    }
    # Todos os valores FrogDevland* do Run e chaves FrogDevland.Ilhas* do AUMID (rastro de instancia de teste conta).
    $run = Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -ErrorAction SilentlyContinue
    if ($run) {
        $run.PSObject.Properties | Where-Object { $_.Name -like "FrogDevland*" } | ForEach-Object { $out["HKCU Run $($_.Name)"] = "$($_.Value)" }
    }
    Get-ChildItem "HKCU:\Software\Classes\AppUserModelId" -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -like "FrogDevland.Ilhas*" } |
        ForEach-Object { $out["HKCU AUMID $($_.PSChildName)"] = "$((Get-ItemProperty $_.PSPath).DisplayName)" }
    return $out
}
if ($Snapshot) {
    Get-State | ConvertTo-Json -Depth 3 | Set-Content -Encoding utf8 $Snapshot
    Write-Output "snapshot: $Snapshot"
} elseif ($Compare) {
    $before = Get-Content $Compare -Raw | ConvertFrom-Json
    $now = Get-State
    $diff = @()
    foreach ($p in $before.PSObject.Properties) {
        if (-not $now.Contains($p.Name)) { $diff += "sumiu: $($p.Name)" }
        elseif ("$($now[$p.Name])" -ne "$($p.Value)") { $diff += "mudou: $($p.Name)" }
    }
    foreach ($k in $now.Keys) { if (-not $before.PSObject.Properties[$k]) { $diff += "novo: $k" } }
    if ($diff.Count -eq 0) { Write-Output "guard: nada do usuario mudou" } else { $diff | ForEach-Object { Write-Output $_ }; exit 1 }
}
