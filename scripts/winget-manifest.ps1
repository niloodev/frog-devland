# Gera o manifesto do winget de uma release (3 arquivos YAML) e valida com `winget validate`.
# Uso: .\scripts\winget-manifest.ps1 -Version 1.3.0 [-Zip <pacote ja baixado>] [-Out target\winget]
# Sem -Zip, baixa o da release e confere com o update.json assinado. Enviar: PR no microsoft/winget-pkgs com a pasta gerada (depois da release publicada).
param([Parameter(Mandatory = $true)][string]$Version, [string]$Zip = "", [string]$Out = "")
$ErrorActionPreference = "Stop"
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "versao fora do formato X.Y.Z: $Version" }
if (-not $Out) { $Out = "$PSScriptRoot\..\target\winget" }
$id = "niloodev.FrogDevland"
$url = "https://github.com/niloodev/frog-devland/releases/download/v$Version/frog-devland-v$Version-windows-x64.zip"
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$dir = Join-Path $Out "manifests\n\niloodev\FrogDevland\$Version"
New-Item -ItemType Directory -Force $dir | Out-Null
if (-not $Zip) {
    $Zip = Join-Path $Out "frog-devland-v$Version.zip"
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $web = New-Object Net.WebClient
    $web.DownloadFile($url, $Zip)
    $base = $url.Substring(0, $url.LastIndexOf("/"))
    $json = $web.DownloadData("$base/update.json"); $hex = $web.DownloadString("$base/update.json.sig").Trim()
    $pub = [IO.File]::ReadAllLines((Resolve-Path "$PSScriptRoot\..\crates\updater\update-key.hex").Path) | Where-Object { $_ -match '^[0-9a-f]{128}$' } | Select-Object -First 1
    if (-not $pub) { throw "sem chave publica em crates\updater\update-key.hex" }
    function ConvertFrom-Hex([string]$h) { [byte[]](0..($h.Length / 2 - 1) | ForEach-Object { [Convert]::ToByte($h.Substring($_ * 2, 2), 16) }) }
    # Bloco publico do CNG: "ECS1", tamanho da coordenada (32), X e Y.
    $blob = [byte[]](0x45, 0x43, 0x53, 0x31, 32, 0, 0, 0) + (ConvertFrom-Hex $pub)
    $key = [System.Security.Cryptography.CngKey]::Import($blob, [System.Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob)
    if (-not (New-Object System.Security.Cryptography.ECDsaCng $key).VerifyData($json, (ConvertFrom-Hex $hex), [System.Security.Cryptography.HashAlgorithmName]::SHA256)) { throw "a assinatura do update.json nao confere" }
    $want = ([Text.Encoding]::UTF8.GetString($json) | ConvertFrom-Json).zip.sha256
    if ((Get-FileHash -LiteralPath $Zip -Algorithm SHA256).Hash -ne $want) { throw "o pacote baixado nao e o assinado" }
}
$sha = (Get-FileHash -LiteralPath $Zip -Algorithm SHA256).Hash
$schema = "https://aka.ms/winget-manifest"
function Write-Yaml([string]$name, [string]$kind, [string]$body) {
    $head = "# yaml-language-server: `$schema=$schema.$kind.1.10.0.schema.json`n`nPackageIdentifier: $id`nPackageVersion: $Version`n"
    [IO.File]::WriteAllText((Join-Path $dir $name), ($head + $body.Replace("`r`n", "`n").Trim() + "`nManifestType: $kind`nManifestVersion: 1.10.0`n"), (New-Object Text.UTF8Encoding $false))
}
Write-Yaml "$id.yaml" "version" "DefaultLocale: en-US"
# Os quatro exes ficam juntos na pasta do pacote; o app resolve o link de WinGet\Links (app::exe).
Write-Yaml "$id.installer.yaml" "installer" @"
MinimumOSVersion: 10.0.19041.0
InstallerType: zip
NestedInstallerType: portable
NestedInstallerFiles:
- RelativeFilePath: frog-devland.exe
  PortableCommandAlias: frog-devland
- RelativeFilePath: frog-statusline.exe
  PortableCommandAlias: frog-statusline
- RelativeFilePath: frog-swamp-hook.exe
  PortableCommandAlias: frog-swamp-hook
- RelativeFilePath: frog-mcp-bridge.exe
  PortableCommandAlias: frog-mcp-bridge
UpgradeBehavior: install
Installers:
- Architecture: x64
  InstallerUrl: $url
  InstallerSha256: $sha
"@
Write-Yaml "$id.locale.en-US.yaml" "defaultLocale" @"
PackageLocale: en-US
Publisher: niloodev
PublisherUrl: https://github.com/niloodev
PublisherSupportUrl: https://github.com/niloodev/frog-devland/issues
PackageName: Frog Devland
PackageUrl: https://github.com/niloodev/frog-devland
License: MIT
LicenseUrl: https://github.com/niloodev/frog-devland/blob/main/LICENSE
ShortDescription: Desktop islands for Windows developers, with system, WSL, Docker, projects, tasks and AI agents.
Moniker: frog-devland
Tags:
- desktop
- developer-tools
- docker
- kanban
- widgets
- wsl
ReleaseNotesUrl: https://github.com/niloodev/frog-devland/releases/tag/v$Version
"@
& winget validate --manifest $dir --disable-interactivity
if ($LASTEXITCODE -ne 0) { throw "winget validate falhou" }
Write-Output "manifesto em $dir"
