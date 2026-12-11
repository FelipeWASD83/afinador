# Installs the Afinador for the current user, without admin:
#   %LOCALAPPDATA%\Programs\Afinador\<version>\  (afinador.exe, afinador-bench.exe; one folder per version)
#   Start Menu shortcut "Afinador" with the app's own icon
#   -NoStart: does not open the app at the end
# The original value of everything the app changed, the measurements and the settings live in
# %USERPROFILE%\.afinador and are never touched here: undo keeps working after an update or a reinstall.
#
# From the source folder:      powershell -ExecutionPolicy Bypass -File tools\install.ps1
# From an unpacked release zip: powershell -ExecutionPolicy Bypass -File install.ps1
# Uninstall:                    powershell -ExecutionPolicy Bypass -File tools\install.ps1 -Remove
#   (removing the app does not undo what it applied: use "Desfazer tudo" in Ajustes first if you want that)
#
# For installers that test in a throwaway folder (the Desktop Glow setup): -Root and -ShortcutDir move the install
# folder and the shortcut folder. Without them everything goes where it always went.
param(
    [string]$From = "",
    [switch]$Remove,
    [switch]$NoStart,
    [string]$Root = "",
    [string]$ShortcutDir = ""
)
$ErrorActionPreference = "Stop"

$root = if ($Root) { $Root } else { Join-Path $env:LOCALAPPDATA "Programs\Afinador" }
$menuDir = if ($ShortcutDir) { $ShortcutDir } else { [Environment]::GetFolderPath("Programs") }
$menu = Join-Path $menuDir "Afinador.lnk"

function Stop-Afinador {
    Get-Process -Name "afinador", "afinador-bench" -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($root, [StringComparison]::OrdinalIgnoreCase) } | Stop-Process -Force
    Start-Sleep -Milliseconds 300
}

# the one-time "measure RAM at the next sign-in" task points at the exe of one version folder
function Remove-BootTask {
    Get-ScheduledTask -ErrorAction SilentlyContinue | Where-Object {
        ($_.TaskPath -eq "\Afinador\" -and $_.TaskName -eq "Measure boot RAM") -or ($_.TaskPath -eq "\" -and $_.TaskName -eq "Afinador - Measure boot RAM")
    } | ForEach-Object { Unregister-ScheduledTask -TaskName $_.TaskName -TaskPath $_.TaskPath -Confirm:$false -ErrorAction SilentlyContinue }
}

if ($Remove) {
    Stop-Afinador
    Remove-BootTask
    Remove-Item -Force $menu -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
    Write-Host "Afinador removido. O que ele aplicou continua aplicado; os valores originais continuam em $env:USERPROFILE\.afinador"
    exit 0
}

if (-not $From -and (Test-Path (Join-Path $PSScriptRoot "afinador.exe"))) {
    # running from an unpacked release zip
    $From = $PSScriptRoot
}
if (-not $From) {
    $source = Split-Path -Parent $PSScriptRoot
    $From = Join-Path $source "target\release"
    if (-not (Test-Path (Join-Path $From "afinador.exe")) -or -not (Test-Path (Join-Path $From "afinador-bench.exe"))) {
        Push-Location $source
        cargo build --release -p afinador -p afinador-bench
        Pop-Location
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    }
}
foreach ($f in "afinador.exe", "afinador-bench.exe") {
    if (-not (Test-Path (Join-Path $From $f))) { throw "$f not found in $From" }
}

$version = (Get-Item (Join-Path $From "afinador.exe")).VersionInfo.ProductVersion
if (-not ($version -match '^\d+\.\d+\.\d+$')) { throw "could not read the version of afinador.exe" }
$dest = Join-Path $root $version

$hadBootTask = $null -ne (Get-ScheduledTask -ErrorAction SilentlyContinue | Where-Object { $_.TaskName -like "*Measure boot RAM" -and $_.TaskPath -like "\Afinador*" -or $_.TaskName -eq "Afinador - Measure boot RAM" })
Stop-Afinador
New-Item -ItemType Directory -Force $dest | Out-Null
Copy-Item (Join-Path $From "afinador.exe"), (Join-Path $From "afinador-bench.exe") $dest -Force

$shell = New-Object -ComObject WScript.Shell
New-Item -ItemType Directory -Force $menuDir | Out-Null
$lnk = $shell.CreateShortcut($menu)
$lnk.TargetPath = Join-Path $dest "afinador.exe"
$lnk.WorkingDirectory = $dest
$lnk.IconLocation = (Join-Path $dest "afinador.exe") + ",0"
$lnk.Description = "Afinador: Windows mais leve para jogar, com medição antes e depois"
$lnk.Save()

# other version folders (older installs) go
Get-ChildItem -Path $root -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^\d+\.\d+\.\d+' -and $_.Name -ne $version } | ForEach-Object {
    Remove-Item -Recurse -Force $_.FullName -ErrorAction SilentlyContinue
}
if ($hadBootTask) {
    # the pending measurement pointed at the old folder: set it again for the new one (3 minutes, the app's default)
    Remove-BootTask
    Write-Host "A medição de RAM marcada para o próximo início foi cancelada pela atualização; marque de novo em Desempenho."
}

Write-Host "Instalado em $dest"
Write-Host "Atalho: $menu"
if (-not $NoStart) {
    Start-Process (Join-Path $dest "afinador.exe")
}
