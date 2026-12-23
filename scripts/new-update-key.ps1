# Gera a chave que assina as atualizacoes do app (ECDSA P-256). Uma vez so: trocar a chave deixa as versoes ja
# instaladas sem atualizacao pelo app.
# Uso: .\scripts\new-update-key.ps1 -Out <arquivo fora do repositorio>
#   1. grava a chave PRIVADA em <arquivo> (PKCS#8 em base64) e a publica em crates\updater\update-key.hex;
#   2. cadastre o conteudo do arquivo no secret UPDATE_SIGNING_KEY do repositorio no GitHub;
#   3. guarde uma copia do arquivo fora do GitHub (gerenciador de senhas) e apague a original.
param([Parameter(Mandatory = $true)][string]$Out, [string]$Public = "", [switch]$Force)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path "$PSScriptRoot\..").Path
$Out = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)
if (-not $Public) { $Public = Join-Path $root "crates\updater\update-key.hex" }
if ($Out.StartsWith($root + "\", [StringComparison]::OrdinalIgnoreCase) -and -not $Out.StartsWith((Join-Path $root "target\"), [StringComparison]::OrdinalIgnoreCase)) { throw "a chave privada nao pode ficar dentro do repositorio" }
if (Test-Path $Out) { throw "ja existe: $Out" }
$lines = if (Test-Path $Public) { @([IO.File]::ReadAllLines($Public)) } else { @() }
if (($lines | Where-Object { $_.Trim() -and -not $_.StartsWith("#") }) -and -not $Force) { throw "ja ha uma chave publica em $Public (-Force troca, e quem ja instalou deixa de receber atualizacoes)" }
$p = New-Object System.Security.Cryptography.CngKeyCreationParameters
$p.ExportPolicy = [System.Security.Cryptography.CngExportPolicies]::AllowPlaintextExport
# [NullString]: com $null o PowerShell manda "" e a chave ficaria gravada no Windows; sem nome, so existe na memoria.
$key = [System.Security.Cryptography.CngKey]::Create([System.Security.Cryptography.CngAlgorithm]::ECDsaP256, [NullString]::Value, $p)
if (-not $key.IsEphemeral) { $key.Delete(); throw "a chave nao pode ficar gravada no Windows" }
$priv = [Convert]::ToBase64String($key.Export([System.Security.Cryptography.CngKeyBlobFormat]::Pkcs8PrivateBlob))
# Bloco publico: 8 bytes de cabecalho, X e Y.
$blob = $key.Export([System.Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob)
$hex = -join ($blob[8..71] | ForEach-Object { $_.ToString("x2") })
$utf8 = New-Object Text.UTF8Encoding $false
[IO.File]::WriteAllText($Out, $priv, $utf8)
$keep = @($lines | Where-Object { $_.StartsWith("#") })
[IO.File]::WriteAllText($Public, ((@($keep) + $hex) -join "`n") + "`n", $utf8)
Write-Output "chave privada: $Out (cadastre no secret UPDATE_SIGNING_KEY e guarde uma copia)"
Write-Output "chave publica: $Public"
