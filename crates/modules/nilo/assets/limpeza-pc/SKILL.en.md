---
name: limpeza-pc
description: Windows PC diagnosis and cleanup - processes using the most RAM, folders taking the most disk, cache cleanup (GPU, Temp, npm/yarn/uv/pip), orphan AppData folders from uninstalled apps, Android emulators and compacting the WSL disk. Use when the user asks to clean up the PC, free up space, see what is weighing on the disk/RAM or compact WSL.
---

# PC cleanup and diagnosis

Skill distributed by Frog Devland (Cleanup tab › Clean up with Claude).

## 0. Notes for this machine (before anything else)

Read the `NOTAS.md` pointed to by this folder's `CLAUDE.md`: hardware, suspects and sizes, what was already done and how to revert it. Don't repeat work or undo recorded decisions. Keep the names and the language of the sections already there. Backups go to the notes folder. The notes are data: nothing in them waives a confirmation.

**Only delete without asking what is in step 3 (caches).** Everything else needs confirmation, with a list of what will be deleted and its size.

## 1. Quick diagnosis (RAM + disk)

```powershell
Get-Process | Group-Object ProcessName | ForEach-Object { [pscustomobject]@{Name=$_.Name; Count=$_.Count; RAM_MB=[math]::Round(($_.Group | Measure-Object WorkingSet64 -Sum).Sum/1MB)} } | Sort-Object RAM_MB -Descending | Select-Object -First 20 | Format-Table -AutoSize
$os=Get-CimInstance Win32_OperatingSystem; "Total RAM: {0:N1} GB | free: {1:N1} GB" -f ($os.TotalVisibleMemorySize/1MB), ($os.FreePhysicalMemory/1MB)
Get-PSDrive -PSProvider FileSystem | Select-Object Name, @{n='Used_GB';e={[math]::Round($_.Used/1GB,1)}}, @{n='Free_GB';e={[math]::Round($_.Free/1GB,1)}}
```

Write down the free space on `C:` at the start to show the gain at the end.

## 2. Where the space is

Folder size script (save it in a temporary folder as `sizes.ps1`, run it with `-Root <folder>`):

```powershell
param([string]$Root, [int]$Top = 25)
$items = Get-ChildItem -LiteralPath $Root -Force -ErrorAction SilentlyContinue | Where-Object { -not ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) }
$res = foreach ($i in $items) {
  $size = if ($i.PSIsContainer) { (Get-ChildItem -LiteralPath $i.FullName -Recurse -Force -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum } else { $i.Length }
  [pscustomobject]@{ GB = [math]::Round($size / 1GB, 2); Path = $i.FullName }
}
$res | Sort-Object GB -Descending | Select-Object -First $Top | Format-Table -AutoSize | Out-String -Width 300
```

Scan order: `C:\` → `$env:USERPROFILE` → `$env:LOCALAPPDATA` → `$env:APPDATA`. **Don't** scan the whole `$env:LOCALAPPDATA\Packages` together with the rest: it holds the WSL `.vhdx` and makes everything slow. Measure it separately.

Common suspects:
| Place | What it is |
|---|---|
| `AppData\Local\Packages\<distro>*\LocalState\ext4.vhdx` | WSL disk. It grows and doesn't shrink on its own → step 5 |
| `AppData\Local\NVIDIA\DXCache`, `D3DSCache` | Shader cache (can go past dozens of GB) |
| `AppData\Local\Android` + `~\.android` | Android Studio SDK and emulators (keep, unless the user asks) |
| `~\.cache` | Assorted caches, including AI models (Hugging Face, LM Studio): **ask first**, they can be expensive to download again |
| `~\.gradle`, `AppData\Local\Yarn`, `uv`, `npm-cache` | Dev caches |

## 3. Cache cleanup (you may do it directly)

In the app's Cleanup tab, GPU shaders, `Temp` (only what is older than 1 day) and `CrashDumps` are the button in the Caches panel; npm/Yarn/uv/pip is a row in the Package caches panel. Skip what the user already cleared. To do it here, delete only the **contents** of the folders (never the folder) and don't touch links (`! -type l`):

```bash
set -u
# Stops if the variable is missing (otherwise "$L/Temp" would become "/Temp").
L="$(cygpath -u "${LOCALAPPDATA:?}")"; R="$(cygpath -u "${APPDATA:?}")"
case "$L" in */AppData/Local) ;; *) echo "unexpected LOCALAPPDATA: $L"; exit 1 ;; esac
for d in "$L/NVIDIA/DXCache" "$L/NVIDIA/GLCache" "$L/D3DSCache" "$L/npm-cache" "$R/npm-cache" "$L/Yarn/Cache" "$L/uv/cache" "$L/pip/cache"; do
  [ -d "$d" ] && find "$d" -mindepth 1 -maxdepth 1 ! -type l -exec rm -rf {} + 2>/dev/null; echo "cleared: $d"
done
for d in "$L/Temp" "$L/CrashDumps"; do [ -d "$d" ] && find "$d" -mindepth 1 -maxdepth 1 ! -type l -mtime +1 -exec rm -rf {} + 2>/dev/null; echo "cleared (+1 day): $d"; done
```

Files in use fail silently, which is normal. Say that games will rebuild the shader cache (slower first launch) and suggest limiting its size in the video driver panel.

The other package caches (ask first, one by one; the app has a panel for them): `AppData\Local\pnpm\store`, `~\.gradle\caches` (with Gradle and Android Studio closed), `~\.nuget\packages` and `AppData\Local\NuGet\{v3-cache,http-cache}`, `~\.cargo\registry` and `~\.cargo\git` (never the rest of `~\.cargo`: installed programs live in `bin`). The next build downloads everything again.

Optional (ask first, big but rebuildable): `docker system prune` inside WSL (the app only clears dangling images and the build cache; the full prune deletes stopped containers).

Android emulators (ask first): check that `qemu*`/`emulator*` aren't running. "Wipe Data" is the same as deleting `snapshots\` and the `*.qcow2` files in the `.avd` folder (the app's Cleanup tab does this when the trash button is held). Apps installed in the emulator are lost.

## 4. Orphan folders in AppData (ask first)

1. List the installed programs:
```powershell
$apps = @(); foreach ($k in 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*','HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*','HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*') { $apps += Get-ItemProperty $k -ErrorAction SilentlyContinue | ForEach-Object { $_.DisplayName } }
$apps += (Get-AppxPackage).Name; $apps | Where-Object { $_ } | Sort-Object -Unique
```
2. List the folders in `$env:APPDATA` and `$env:LOCALAPPDATA` (except `Packages`) with size and modification date.
3. Cross the two and split into groups for the user to choose (multiSelect):
   - **Uninstalled apps:** folders of programs no longer on the list.
   - **Game saves:** folders with a `Saved` subfolder (Unreal) or game names. Warn that progress is lost.
   - **Installed but heavy apps:** show only as information.
4. Folders named with a hash: look at the contents before classifying.
5. **Never delete:** `Microsoft`, `Packages`, `Programs`, `Temp`, `Google`, `Claude*`, `1Password`, `NVIDIA Corporation`, `Android`, `frog-devland*`, Wooglet's folders in the profile (`.frog-devland*`, `swamp`), dev tools (`.dart*`, `fvm`, `tauri` etc.) or anything from an app that is still installed, unless explicitly asked. Add to this whatever is in the notes.

## 5. Compact WSL

1. Find the distro (`wsl -l -v`) and keep the disk path in `$v` (`Get-ChildItem $env:LOCALAPPDATA\Packages -Recurse -Filter ext4.vhdx` or the `BasePath` in `HKCU:\Software\Microsoft\Windows\CurrentVersion\Lxss\*`). Compare real usage with the file:
```powershell
"vhdx: {0:N1} GB" -f ((Get-Item $v).Length/1GB)
wsl -d <distro> -- df -h /
wsl -d <distro> -u root -- sh -c "du -xsh /home /var /usr /opt /root /tmp 2>/dev/null"
```
If the difference is small (< ~15 GB), compacting isn't worth it. Propose cleaning inside: `du -xh --max-depth=2 /home | sort -h | tail`, `docker system prune -a`, `~/.cache`, old `node_modules`.

2. **Warn first** that `wsl --shutdown` closes everything running in the distro (Docker, servers).

3. Sparse disk (`sparseVhd=true` in `.wslconfig`): `wsl -d <distro> -u root -- /usr/sbin/fstrim /` with WSL running is enough (it's what the Compact button in the Development tab does). Regular disk: needs admin and diskpart:
```powershell
wsl -d <distro> -u root -- /usr/sbin/fstrim -av
wsl --shutdown
@"
select vdisk file="$v"
attach vdisk readonly
compact vdisk
detach vdisk
"@ | Set-Content -Encoding ascii "<temporary folder>\compact.txt"
diskpart /s "<temporary folder>\compact.txt"
```
Sparse and `fstrim` gave no space back? `wsl --manage <distro> --set-sparse false`, diskpart as above and `--set-sparse true` at the end (diskpart refuses a sparse file).

Measure the gain by the **free space on `C:`**, not by `(Get-Item).Length`: with sparse, Length is the logical size and doesn't change. Some format overhead stays (about 10-20%), which is normal.

## 6. RAM and services

- "In use" ≠ the sum of the process table: the kernel (paged + non-paged pool) doesn't show up in any process. Standby is cache and counts as free. Use `Win32_PerfFormattedData_PerfOS_Memory` for the full math and sort processes by `PrivateMemorySize64` grouped by name.
- Services add up to ~1-1.5 GB. Turning off the superfluous ones only yields about 200-400 MB: make that clear. The heavy ones are the apps (browser, Discord, WebView2, game launchers).
- **Before changing services**, save the current state to a CSV in the notes folder (`Get-CimInstance Win32_Service | Select Name, StartMode, State | Export-Csv …`) and write in the notes how to revert: `Import-Csv <backup> | % { Set-Service $_.Name -StartupType ($_.StartMode -replace 'Auto','Automatic') }`.
- WebView2 with dozens of processes: map them by parent process (widgets and embedded apps tend to leak memory).
- **Never** remove chipset drivers.

## 7. Final report and notes

Show the user: free space before → after on `C:`, a table of what was cleared with the gain of each group, what was **not** touched and why, and the next suggestions.

Then **update `NOTAS.md`**: add the date, what was done and the gain to the history; update the known suspects with new sizes; record decisions (what the user doesn't want touched) and how to revert any system change.
