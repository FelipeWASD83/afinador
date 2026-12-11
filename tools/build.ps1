# Builds the Afinador (release) and makes the package that goes into a GitHub release:
#   dist\Afinador-<version>-win-x64.zip  (afinador.exe, afinador-bench.exe, install.ps1, LICENSE when there is one)
#   dist\Afinador-<version>-win-x64.zip.sha256
# Usage: powershell -ExecutionPolicy Bypass -File tools\build.ps1
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$version = (Select-String -Path "Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
Write-Host "Afinador $version"

# half the cores: a long build at 100% on every core is avoided on this PC
if (-not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = [string][Math]::Max(1, [int]([Environment]::ProcessorCount / 2)) }
cargo build --release -p afinador -p afinador-bench
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
# CARGO_TARGET_DIR moves the build output (publicar-versao.ps1 -SoGerar keeps it outside the exported source)
$release = if ($env:CARGO_TARGET_DIR) { Join-Path $env:CARGO_TARGET_DIR "release" } else { "target\release" }

$dist = Join-Path $root "dist"
$stage = Join-Path $dist "stage"
Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item (Join-Path $release "afinador.exe"), (Join-Path $release "afinador-bench.exe"), "tools\install.ps1" $stage
if (Test-Path "LICENSE") { Copy-Item "LICENSE" $stage }

$zip = Join-Path $dist "Afinador-$version-win-x64.zip"
Remove-Item -Force $zip -ErrorAction SilentlyContinue
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip
Remove-Item -Recurse -Force $stage

$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
[IO.File]::WriteAllText("$zip.sha256", "$hash  $(Split-Path -Leaf $zip)`n")
Write-Host "package: $zip"
Write-Host "sha256:  $hash"
