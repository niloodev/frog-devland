# Atualizacao de ponta a ponta, com exes de verdade, numa pasta descartavel (target\update-test) e na instancia
# "updtest": origem local, chave e versoes de teste (feature test-update, fora da release). ~1 min depois do build.
# Uso: .\scripts\test-update.ps1 [-NoBuild] [-Only <caso,caso>]
param([switch]$NoBuild, [string[]]$Only = @())
$ErrorActionPreference = "Stop"
$root = (Resolve-Path "$PSScriptRoot\..").Path
$lab = Join-Path $root "target\update-test"
$inst = "updtest"
$names = "frog-devland.exe", "frog-statusline.exe", "frog-swamp-hook.exe", "frog-mcp-bridge.exe"
$app = Join-Path $lab "app"
$local = Join-Path $env:LOCALAPPDATA "frog-devland-$inst"
$cfg = Join-Path $lab "cfg"
$log = Join-Path $local "frog-devland.log"
$upd = Join-Path $local "update"
$old, $new = "1.3.0", "1.4.0"

function Stop-Ours { Get-Process -Name "frog-devland", "frog-statusline" -ErrorAction SilentlyContinue | Where-Object { $_.Path -and ($_.Path.StartsWith($lab) -or $_.Path.StartsWith($local)) } | ForEach-Object { try { Stop-Process -Id $_.Id -Force; $_.WaitForExit(5000) | Out-Null } catch {} } }
function Remove-Dir($d) { if (Test-Path $d) { & icacls $d /reset /t /q 2>$null | Out-Null; Remove-Item $d -Recurse -Force } }

if (-not $NoBuild) {
    $ErrorActionPreference = "Continue"
    foreach ($v in $old, $new) {
        $env:DEVLAND_TEST_VERSION = $v
        & cargo build -p frog-devland -p frog-statusline -p frog-swamp-hook -p frog-mcp-bridge --features frog-devland/test-update --target-dir (Join-Path $root "target\update-build") 2>&1 | ForEach-Object { "$_" } | Select-Object -Last 1
        if ($LASTEXITCODE -ne 0) { throw "build falhou" }
        $d = Join-Path $lab "bin-$v"
        New-Item -ItemType Directory -Force $d | Out-Null
        foreach ($n in $names) {
            Copy-Item (Join-Path $root "target\update-build\debug\$n") (Join-Path $d $n) -Force
            # Os auxiliares nao mudam entre as versoes: um byte no fim (ignorado pelo Windows) distingue os quatro.
            $s = [IO.File]::Open((Join-Path $d $n), "Append"); $s.WriteByte([byte][char]$v[2]); $s.Close()
        }
    }
    Remove-Item Env:\DEVLAND_TEST_VERSION
    $ErrorActionPreference = "Stop"
}
Stop-Ours
$keyFile = Join-Path $lab "key.b64"; $pub = Join-Path $lab "key.hex"
Remove-Item $keyFile, $pub -ErrorAction SilentlyContinue
& "$PSScriptRoot\new-update-key.ps1" -Out $keyFile -Public $pub | Out-Null
$env:UPDATE_SIGNING_KEY = [IO.File]::ReadAllText($keyFile)
$env:DEVLAND_UPDATE_KEY = ([IO.File]::ReadAllText($pub)).Trim()
function New-Release([string]$version, [string]$bin) {
    $d = Join-Path $lab "release-$version"
    Remove-Dir $d; New-Item -ItemType Directory -Force $d | Out-Null
    $zip = Join-Path $d "frog-devland-v$version-windows-x64.zip"
    Compress-Archive -Path ($names | ForEach-Object { Join-Path $bin $_ }) -DestinationPath $zip -CompressionLevel Fastest
    & "$PSScriptRoot\sign-update.ps1" -Version $version -Bin $bin -Zip $zip -Out $d -Public $pub | Out-Null
    $d
}
$relNew = New-Release $new (Join-Path $lab "bin-$new")
$relOld = New-Release "1.2.0" (Join-Path $lab "bin-$new")

function Get-Version { # "1.3.0", "1.4.0" ou "misturado"
    $v = foreach ($n in $names) { $h = (Get-FileHash (Join-Path $app $n)).Hash; foreach ($x in $old, $new) { if ((Get-FileHash (Join-Path $lab "bin-$x\$n")).Hash -eq $h) { $x } } }
    $u = @($v | Select-Object -Unique)
    if ($u.Count -eq 1 -and @($v).Count -eq 4) { $u[0] } else { "misturado" }
}
function Reset-Lab([string]$from, [string]$mode = "auto", [bool]$island = $false) {
    Stop-Ours; Remove-Dir $app; Remove-Dir $local; Remove-Dir $cfg
    New-Item -ItemType Directory -Force $app, $cfg | Out-Null
    Copy-Item (Join-Path $lab "bin-$old\*.exe") $app
    $isl = "`n[[island]]`nid = `"tasks`"`narea = [0, 0, 3, 4]`nmodule = `"tasks`"`nvisible = $("$island".ToLower())`n"
    [IO.File]::WriteAllText((Join-Path $cfg "config.toml"), "version = 2`nsetup = 1`nupdates = $("$($mode -ne 'off')".ToLower())`nauto_update = $("$($mode -eq 'auto')".ToLower())`n$isl`n[mcp]`nenabled = false`n")
    $env:DEVLAND_UPDATE_DIR = $from
    Remove-Item Env:\DEVLAND_TEST_RESTART, Env:\DEVLAND_TEST_BREAK -ErrorAction SilentlyContinue
}
function Start-App { Start-Process (Join-Path $app "frog-devland.exe") -ArgumentList "--instance", $inst, "--config", "`"$cfg`"" -WindowStyle Hidden | Out-Null }
function Wait-Log([string]$pattern, [int]$sec = 25) {
    $end = (Get-Date).AddSeconds($sec)
    while ((Get-Date) -lt $end) {
        if ((Test-Path $log) -and (Select-String -Path $log -Pattern $pattern -Encoding utf8 -Quiet)) { return }
        Start-Sleep -Milliseconds 150
    }
    throw "nao apareceu no log: $pattern"
}
function Assert([bool]$ok, [string]$what) { if (-not $ok) { throw $what } }
function Get-Running { @(Get-Process -Name "frog-devland" -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq (Join-Path $app "frog-devland.exe") }).Count }

$cases = [ordered]@{
    "proxima-abertura" = {
        Reset-Lab $relNew; Start-App; Wait-Log "$new baixada e conferida"
        Assert ((Get-Version) -eq $old) "trocou sem pedir"
        Stop-Ours; Start-App; Wait-Log "atualizado para a $new"
        Assert ((Get-Version) -eq $new) "nao trocou"
        # A abertura seguinte varre os .old e nao baixa de novo.
        Stop-Ours; Start-App; Start-Sleep 2
        Assert (@(Get-ChildItem $app).Count -eq 4) "sobrou arquivo na pasta do app"
        Assert (-not (Test-Path (Join-Path $upd $new))) "sobrou o preparo"
    }
    "reiniciar" = {
        Reset-Lab $relNew "auto" $true; $env:DEVLAND_TEST_RESTART = "1"
        Start-App; Wait-Log "atualizado para a $new"
        Assert ((Get-Version) -eq $new) "nao trocou"; Assert ((Get-Running) -eq 1) "nao ficou uma copia aberta"
    }
    "so-avisar" = { Reset-Lab $relNew "notify"; Start-App; Wait-Log "nova dispon.vel: $new"; Start-Sleep 1; Assert (-not (Test-Path $upd)) "baixou sem pedir" }
    "desligado" = { Reset-Lab $relNew "off"; Start-App; Wait-Log "iniciando"; Start-Sleep 2; Assert (-not (Select-String -Path $log -Pattern "nova dispon" -Quiet)) "consultou desligado" }
    "assinatura-errada" = {
        $bad = Join-Path $lab "bad-sig"; Remove-Dir $bad; Copy-Item $relNew $bad -Recurse
        $p = Join-Path $bad "update.json"; [IO.File]::WriteAllText($p, ([IO.File]::ReadAllText($p) -replace [regex]::Escape($new), "1.5.0"))
        Reset-Lab $bad; Start-App; Wait-Log "assinatura n.o confere"; Assert (-not (Test-Path $upd)) "baixou sem assinatura"
    }
    "zip-alterado" = {
        $bad = Join-Path $lab "bad-zip"; Remove-Dir $bad; Copy-Item $relNew $bad -Recurse
        $z = (Get-ChildItem $bad -Filter *.zip).FullName; $b = [IO.File]::ReadAllBytes($z); $b[1000] = $b[1000] -bxor 1; [IO.File]::WriteAllBytes($z, $b)
        Reset-Lab $bad; Start-App; Wait-Log "diferente do assinado"
        Assert (@(Get-ChildItem $upd -ErrorAction SilentlyContinue).Count -eq 0) "sobrou o pacote alterado"
    }
    "versao-menor" = { Reset-Lab $relOld; Start-App; Wait-Log "iniciando"; Start-Sleep 3; Assert (-not (Test-Path $upd)) "baixou versao menor"; Assert ((Get-Running) -eq 1) "fechou" }
    "queda-no-meio" = {
        Reset-Lab $relNew "off"; New-Item -ItemType Directory -Force $upd | Out-Null
        # Como ficaria: dois auxiliares ja trocados, o app ainda nao.
        foreach ($n in $names[2], $names[3]) { Rename-Item (Join-Path $app $n) "$n.old"; Copy-Item (Join-Path $lab "bin-$new\$n") (Join-Path $app $n) }
        [IO.File]::WriteAllText((Join-Path $upd "trying"), $new)
        Start-App; Wait-Log "interrompida: desfeita"; Assert ((Get-Version) -eq $old) "nao voltou"
    }
    "queda-sem-exe" = {
        Reset-Lab $relNew "off"; New-Item -ItemType Directory -Force $upd | Out-Null
        # O pior instante: um auxiliar ja saiu do nome e o novo ainda nao entrou.
        Rename-Item (Join-Path $app $names[3]) "$($names[3]).old"
        [IO.File]::WriteAllText((Join-Path $upd "trying"), "$new`n$app")
        Start-App; Wait-Log "interrompida: desfeita"; Assert ((Get-Version) -eq $old) "nao voltou"
    }
    "nova-nao-abre" = {
        Reset-Lab $relNew; Start-App; Wait-Log "$new baixada e conferida"; Stop-Ours
        $env:DEVLAND_TEST_BREAK = "1"; Start-App; Wait-Log "a anterior voltou"
        Assert ((Get-Version) -eq $old) "nao voltou"; Start-Sleep 3
        Assert ((Get-Running) -eq 1) "a anterior nao reabriu"
        # Nao insiste na versao que falhou.
        Stop-Ours; Start-App; Start-Sleep 3
        Assert ((Get-Version) -eq $old) "insistiu"; Assert ((Get-Running) -eq 1) "nao ficou aberta"
    }
    "status-line-em-uso" = {
        Reset-Lab $relNew; Start-App; Wait-Log "$new baixada e conferida"; Stop-Ours
        $i = New-Object Diagnostics.ProcessStartInfo (Join-Path $app "frog-statusline.exe")
        $i.UseShellExecute = $false; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.CreateNoWindow = $true
        $busy = [Diagnostics.Process]::Start($i)
        Start-App; Wait-Log "atualizado para a $new"
        Assert (-not $busy.HasExited) "a status line nao estava em uso (o caso nao valeu)"
        Assert ((Get-Version) -eq $new) "nao trocou"; $busy.Kill()
    }
    "pasta-sem-escrita" = {
        Reset-Lab $relNew
        # Pela ACL do .NET: o icacls /deny nega tambem o SYNCHRONIZE, e ai o exe nem abre.
        $acl = Get-Acl $app; $who = New-Object Security.Principal.SecurityIdentifier "S-1-1-0"
        $acl.AddAccessRule((New-Object Security.AccessControl.FileSystemAccessRule $who, "CreateFiles,AppendData,Delete,DeleteSubdirectoriesAndFiles", "ContainerInherit,ObjectInherit", "None", "Deny")); Set-Acl $app $acl
        try { Start-App; Wait-Log "nova dispon.vel: $new"; Start-Sleep 1; Assert (-not (Test-Path $upd)) "baixou sem poder trocar"; Assert ((Get-Version) -eq $old) "mexeu nos exes" }
        finally { Stop-Ours; & icacls $app /remove:d "*S-1-1-0" /q | Out-Null }
    }
}
$fail = 0
foreach ($k in $cases.Keys) {
    if ($Only -and $Only -notcontains $k) { continue }
    $t = Get-Date
    try { & $cases[$k]; Write-Output ("ok    {0,-20} {1:n1} s" -f $k, ((Get-Date) - $t).TotalSeconds) }
    catch { $fail++; Write-Output "FALHA $k : $($_.Exception.Message)"; if (Test-Path $log) { Get-Content $log -Encoding utf8 -Tail 12 | ForEach-Object { "      $_" } } }
}
Stop-Ours
foreach ($v in "UPDATE_SIGNING_KEY", "DEVLAND_UPDATE_KEY", "DEVLAND_UPDATE_DIR", "DEVLAND_TEST_RESTART", "DEVLAND_TEST_BREAK") { Remove-Item "Env:\$v" -ErrorAction SilentlyContinue }
Remove-Item "HKCU:\Software\Classes\AppUserModelId\FrogDevland.Ilhas.$inst" -Recurse -ErrorAction SilentlyContinue
Remove-Dir $local; Remove-Dir (Join-Path $env:APPDATA "frog-devland-$inst"); Remove-Item $keyFile -ErrorAction SilentlyContinue
exit $fail
