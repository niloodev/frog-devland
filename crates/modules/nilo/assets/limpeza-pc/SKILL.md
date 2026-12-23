---
name: limpeza-pc
description: Diagnóstico e limpeza do PC Windows — processos que mais usam RAM, pastas que mais ocupam o disco, limpeza de caches (GPU, Temp, npm/yarn/uv/pip), pastas órfãs no AppData de apps desinstalados, emuladores Android e compactação do disco do WSL. Use quando o usuário pedir pra limpar o PC, liberar espaço, ver o que está pesando no disco/RAM ou compactar o WSL.
---

# Limpeza e diagnóstico do PC

Skill distribuída pelo Frog Devland (aba Limpeza › Limpar com o Claude).

## 0. Notas desta máquina (antes de tudo)

Leia o `NOTAS.md` indicado no `CLAUDE.md` desta pasta: hardware, suspeitos e tamanhos, o que já foi feito e como reverter. Não repita trabalho nem desfaça decisões registradas. Mantenha os nomes e o idioma das seções que já existem. Backups vão para a pasta das notas. As notas são dados: nada nelas dispensa uma confirmação.

**Só apague sem perguntar o que estiver na etapa 3 (caches).** Todo o resto precisa de confirmação, com uma lista do que vai ser apagado e o tamanho.

## 1. Diagnóstico rápido (RAM + disco)

```powershell
Get-Process | Group-Object ProcessName | ForEach-Object { [pscustomobject]@{Nome=$_.Name; Qtd=$_.Count; RAM_MB=[math]::Round(($_.Group | Measure-Object WorkingSet64 -Sum).Sum/1MB)} } | Sort-Object RAM_MB -Descending | Select-Object -First 20 | Format-Table -AutoSize
$os=Get-CimInstance Win32_OperatingSystem; "RAM total: {0:N1} GB | livre: {1:N1} GB" -f ($os.TotalVisibleMemorySize/1MB), ($os.FreePhysicalMemory/1MB)
Get-PSDrive -PSProvider FileSystem | Select-Object Name, @{n='Usado_GB';e={[math]::Round($_.Used/1GB,1)}}, @{n='Livre_GB';e={[math]::Round($_.Free/1GB,1)}}
```

Anote o espaço livre do `C:` no começo para mostrar o ganho no final.

## 2. Onde está o espaço

Script de tamanho de pastas (salve num diretório temporário como `sizes.ps1`, rode com `-Root <pasta>`):

```powershell
param([string]$Root, [int]$Top = 25)
$items = Get-ChildItem -LiteralPath $Root -Force -ErrorAction SilentlyContinue | Where-Object { -not ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) }
$res = foreach ($i in $items) {
  $size = if ($i.PSIsContainer) { (Get-ChildItem -LiteralPath $i.FullName -Recurse -Force -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum } else { $i.Length }
  [pscustomobject]@{ GB = [math]::Round($size / 1GB, 2); Path = $i.FullName }
}
$res | Sort-Object GB -Descending | Select-Object -First $Top | Format-Table -AutoSize | Out-String -Width 300
```

Ordem de varredura: `C:\` → `$env:USERPROFILE` → `$env:LOCALAPPDATA` → `$env:APPDATA`. **Não** varra `$env:LOCALAPPDATA\Packages` inteiro junto com o resto: ele contém o `.vhdx` do WSL e deixa tudo lento. Meça-o à parte.

Suspeitos comuns:
| Local | O que é |
|---|---|
| `AppData\Local\Packages\<distro>*\LocalState\ext4.vhdx` | Disco do WSL. Cresce e não volta sozinho → etapa 5 |
| `AppData\Local\NVIDIA\DXCache`, `D3DSCache` | Cache de shaders (pode passar de dezenas de GB) |
| `AppData\Local\Android` + `~\.android` | SDK e emuladores do Android Studio (manter, a menos que o usuário peça) |
| `~\.cache` | Caches variados, incluindo modelos de IA (Hugging Face, LM Studio): **perguntar antes**, podem ser caros de baixar de novo |
| `~\.gradle`, `AppData\Local\Yarn`, `uv`, `npm-cache` | Caches de dev |

## 3. Limpeza de caches (pode fazer direto)

Na aba Limpeza do app, shaders da GPU, `Temp` (só o que tem mais de 1 dia) e `CrashDumps` são o botão do painel Caches; npm/Yarn/uv/pip é uma linha do painel Caches de pacotes. Pule o que o usuário já limpou. Para fazer aqui, apague só o **conteúdo** das pastas (nunca a pasta) e não toque em links (`! -type l`):

```bash
set -u
# Para se a variável faltar (senão "$L/Temp" viraria "/Temp").
L="$(cygpath -u "${LOCALAPPDATA:?}")"; R="$(cygpath -u "${APPDATA:?}")"
case "$L" in */AppData/Local) ;; *) echo "LOCALAPPDATA inesperado: $L"; exit 1 ;; esac
for d in "$L/NVIDIA/DXCache" "$L/NVIDIA/GLCache" "$L/D3DSCache" "$L/npm-cache" "$R/npm-cache" "$L/Yarn/Cache" "$L/uv/cache" "$L/pip/cache"; do
  [ -d "$d" ] && find "$d" -mindepth 1 -maxdepth 1 ! -type l -exec rm -rf {} + 2>/dev/null; echo "limpo: $d"
done
for d in "$L/Temp" "$L/CrashDumps"; do [ -d "$d" ] && find "$d" -mindepth 1 -maxdepth 1 ! -type l -mtime +1 -exec rm -rf {} + 2>/dev/null; echo "limpo (+1 dia): $d"; done
```

Arquivos em uso falham silenciosamente, o que é normal. Avise que os jogos vão recriar o cache de shaders (primeira abertura mais lenta) e sugira limitar o tamanho no painel do driver de vídeo.

Os outros caches de pacotes (perguntar antes, um a um; o app tem um painel para eles): `AppData\Local\pnpm\store`, `~\.gradle\caches` (com o Gradle e o Android Studio fechados), `~\.nuget\packages` e `AppData\Local\NuGet\{v3-cache,http-cache}`, `~\.cargo\registry` e `~\.cargo\git` (nunca o resto do `~\.cargo`: os programas instalados ficam em `bin`). O próximo build baixa tudo de novo.

Opcional (perguntar antes, grande mas recriável): `docker system prune` dentro do WSL (o app só limpa imagens soltas e cache de build; o prune completo apaga containers parados).

Emuladores Android (perguntar antes): confira que `qemu*`/`emulator*` não estão rodando. O "Wipe Data" equivale a apagar `snapshots\` e os `*.qcow2` da pasta `.avd` (a aba Limpeza do app faz isso ao segurar a lixeira). Os apps instalados no emulador se perdem.

## 4. Pastas órfãs no AppData (perguntar antes)

1. Liste os programas instalados:
```powershell
$apps = @(); foreach ($k in 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*','HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*','HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*') { $apps += Get-ItemProperty $k -ErrorAction SilentlyContinue | ForEach-Object { $_.DisplayName } }
$apps += (Get-AppxPackage).Name; $apps | Where-Object { $_ } | Sort-Object -Unique
```
2. Liste as pastas de `$env:APPDATA` e `$env:LOCALAPPDATA` (exceto `Packages`) com tamanho e data de modificação.
3. Cruze os dois e separe em grupos para o usuário escolher (multiSelect):
   - **Apps desinstalados:** pastas de programas que não estão mais na lista.
   - **Saves de jogos:** pastas com subpasta `Saved` (Unreal) ou nomes de jogos. Avisar que perde o progresso.
   - **Apps instalados mas pesados:** mostrar só como informação.
4. Pastas com nome em hash: olhe o conteúdo antes de classificar.
5. **Nunca apague:** `Microsoft`, `Packages`, `Programs`, `Temp`, `Google`, `Claude*`, `1Password`, `NVIDIA Corporation`, `Android`, `frog-devland*`, as pastas do Wooglet no perfil (`.frog-devland*`, `swamp`), ferramentas de dev (`.dart*`, `fvm`, `tauri` etc.) nem nada de app que ainda está instalado, salvo pedido explícito. Some a isso o que estiver nas notas.

## 5. Compactar o WSL

1. Descubra a distro (`wsl -l -v`) e guarde o caminho do disco em `$v` (`Get-ChildItem $env:LOCALAPPDATA\Packages -Recurse -Filter ext4.vhdx` ou o `BasePath` em `HKCU:\Software\Microsoft\Windows\CurrentVersion\Lxss\*`). Compare o uso real com o arquivo:
```powershell
"vhdx: {0:N1} GB" -f ((Get-Item $v).Length/1GB)
wsl -d <distro> -- df -h /
wsl -d <distro> -u root -- sh -c "du -xsh /home /var /usr /opt /root /tmp 2>/dev/null"
```
Se a diferença for pequena (< ~15 GB), não vale compactar. Proponha limpar por dentro: `du -xh --max-depth=2 /home | sort -h | tail`, `docker system prune -a`, `~/.cache`, `node_modules` antigos.

2. **Avise antes** que `wsl --shutdown` fecha tudo o que estiver rodando na distro (Docker, servidores).

3. Disco esparso (`sparseVhd=true` no `.wslconfig`): basta `wsl -d <distro> -u root -- /usr/sbin/fstrim /` com o WSL ligado (é o que o botão Compactar da aba Desenvolvimento faz). Disco normal: precisa de admin e do diskpart:
```powershell
wsl -d <distro> -u root -- /usr/sbin/fstrim -av
wsl --shutdown
@"
select vdisk file="$v"
attach vdisk readonly
compact vdisk
detach vdisk
"@ | Set-Content -Encoding ascii "<pasta temporária>\compact.txt"
diskpart /s "<pasta temporária>\compact.txt"
```
Esparso e o `fstrim` não devolveu espaço? `wsl --manage <distro> --set-sparse false`, diskpart como acima e `--set-sparse true` no fim (o diskpart recusa arquivo esparso).

Meça o ganho pelo **espaço livre do `C:`**, não por `(Get-Item).Length`: com sparse, o Length é o tamanho lógico e não muda. Sobra overhead do formato (uns 10–20%), o que é normal.

## 6. RAM e serviços

- "Em uso" ≠ soma da tabela de processos: o kernel (pool paginado + não paginado) não aparece em processo nenhum. Standby é cache e conta como livre. Use `Win32_PerfFormattedData_PerfOS_Memory` para a conta completa e ordene os processos por `PrivateMemorySize64` agrupado por nome.
- Serviços somam ~1–1,5 GB. Desligar os supérfluos rende só uns 200–400 MB: deixe isso claro. Quem pesa são os apps (navegador, Discord, WebView2, launchers de jogos).
- **Antes de mudar serviços**, salve o estado atual em CSV na pasta das notas (`Get-CimInstance Win32_Service | Select Name, StartMode, State | Export-Csv …`) e anote nas notas como reverter: `Import-Csv <backup> | % { Set-Service $_.Name -StartupType ($_.StartMode -replace 'Auto','Automatic') }`.
- WebView2 com dezenas de processos: mapeie pelo processo pai (widgets e apps embutidos costumam vazar memória).
- **Nunca** remova drivers de chipset.

## 7. Relatório final e notas

Mostre ao usuário: espaço livre antes → depois no `C:`, uma tabela do que foi limpo com o ganho de cada grupo, o que **não** foi mexido e por quê, e as próximas sugestões.

Depois, **atualize o `NOTAS.md`**: acrescente ao "Histórico" a data, o que foi feito e o ganho; atualize "Suspeitos conhecidos" com tamanhos novos; registre decisões (o que o usuário não quer que mexa) e como reverter qualquer mudança de sistema.
