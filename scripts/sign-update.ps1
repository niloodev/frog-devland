# Gera update.json e update.json.sig (o que o app confere antes de baixar qualquer coisa: ADR 0008).
# Uso: $env:UPDATE_SIGNING_KEY = <PKCS#8 em base64>; .\scripts\sign-update.ps1 -Version 1.3.0 -Bin <pasta dos exes> -Zip <pacote> -Out <pasta>
# Falha se a chave nao for o par da publica embutida no app.
param(
    [Parameter(Mandatory = $true)][string]$Version,
    [Parameter(Mandatory = $true)][string]$Bin,
    [Parameter(Mandatory = $true)][string]$Zip,
    [Parameter(Mandatory = $true)][string]$Out,
    [string]$Public = ""
)
$ErrorActionPreference = "Stop"
if ($Version -notmatch '^\d{1,6}\.\d{1,6}\.\d{1,6}$') { throw "versao fora do formato X.Y.Z: $Version" }
if (-not $env:UPDATE_SIGNING_KEY) { throw "falta o secret UPDATE_SIGNING_KEY (scripts\new-update-key.ps1)" }
if (-not $Public) { $Public = "$PSScriptRoot\..\crates\updater\update-key.hex" }
function Get-Entry([string]$path) {
    $f = Get-Item -LiteralPath $path
    [ordered]@{ name = $f.Name; size = $f.Length; sha256 = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLower() }
}
$key = [System.Security.Cryptography.CngKey]::Import([Convert]::FromBase64String($env:UPDATE_SIGNING_KEY.Trim()), [System.Security.Cryptography.CngKeyBlobFormat]::Pkcs8PrivateBlob)
$blob = $key.Export([System.Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob)
$hex = -join ($blob[8..71] | ForEach-Object { $_.ToString("x2") })
$want = [IO.File]::ReadAllLines((Resolve-Path $Public).Path) | Where-Object { $_.Trim() -and -not $_.StartsWith("#") } | Select-Object -First 1
if ("$want".Trim() -ne $hex) { throw "a chave do secret nao e o par da publica em $Public" }
$m = [ordered]@{
    app = "frog-devland"; arch = "x64"; version = $Version
    zip = Get-Entry $Zip
    files = @("frog-devland.exe", "frog-statusline.exe", "frog-swamp-hook.exe", "frog-mcp-bridge.exe" | ForEach-Object { Get-Entry (Join-Path $Bin $_) })
}
$bytes = [Text.Encoding]::UTF8.GetBytes(($m | ConvertTo-Json -Depth 4))
$ecdsa = New-Object System.Security.Cryptography.ECDsaCng $key
$sig = $ecdsa.SignData($bytes, [System.Security.Cryptography.HashAlgorithmName]::SHA256)
if ($sig.Length -ne 64) { throw "assinatura com $($sig.Length) bytes" }
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
[IO.File]::WriteAllBytes((Join-Path $Out "update.json"), $bytes)
[IO.File]::WriteAllText((Join-Path $Out "update.json.sig"), (-join ($sig | ForEach-Object { $_.ToString("x2") })))
Write-Output "update.json da $Version assinado em $Out"
