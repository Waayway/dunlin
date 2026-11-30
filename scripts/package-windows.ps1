# Builds a Dunlin folder and .zip on Windows. RUN THIS ON A WINDOWS MACHINE — it has never
# been executed on the Linux build host, which has no MSVC and no PowerShell on PATH.
#
#   powershell -ExecutionPolicy Bypass -File scripts\package-windows.ps1
#
# Output in target\windows\: Dunlin\ (dunlin.exe + Dunlin.ico) and
# Dunlin-<version>-x86_64.zip.
#
# The icon is shipped NEXT TO the exe rather than embedded in it. Embedding needs a
# Windows resource compiler at build time (the `winresource` crate drives `rc.exe` or
# `windres`), which would mean a build script in crates/dunlin that only does anything on
# Windows — and this phase could not compile or test that path on Linux, so it was not
# added. See "Embedding the icon" in docs/windows-build.md for the exact follow-up.
#
# An installer (WiX or Inno Setup) is a later option; a folder plus a .zip needs no
# tooling and is enough to test with.

$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $root

function Fail($message) {
    Write-Host "FAIL: $message" -ForegroundColor Red
    exit 1
}

# ---------------------------------------------------------------- preflight

if (-not $IsWindows -and $PSVersionTable.Platform -ne $null -and $PSVersionTable.Platform -ne 'Win32NT') {
    Fail 'this script only runs on Windows'
}

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Fail 'cargo is not on PATH: install rustup from https://rustup.rs'
}

# gpui's Windows backend is DirectX through the `windows` crate and needs the MSVC
# toolchain; the GNU target is not a substitute. `link.exe` is the cheapest proof the
# Visual Studio Build Tools (with "Desktop development with C++") are installed.
if (-not (Get-Command link.exe -ErrorAction SilentlyContinue)) {
    Write-Host 'WARNING: link.exe is not on PATH.' -ForegroundColor Yellow
    Write-Host '  Install the "Visual Studio Build Tools" with the'
    Write-Host '  "Desktop development with C++" workload, then run this from a'
    Write-Host '  "x64 Native Tools Command Prompt" (or a PowerShell started from it).'
    Write-Host '  Carrying on anyway: cargo may still find MSVC on its own.'
}

$target = 'x86_64-pc-windows-msvc'
if (Get-Command rustup -ErrorAction SilentlyContinue) {
    $installed = rustup target list --installed
    if ($installed -notcontains $target) {
        Write-Host "installing the $target standard library"
        rustup target add $target
    }
} else {
    Write-Host "note: no rustup; assuming the toolchain already has $target"
}

# Version from Cargo, never retyped here.
$metadata = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
$version = ($metadata.packages | Where-Object { $_.name -eq 'dunlin' }).version
if (-not $version) { $version = '0.0.0' }

Write-Host "Dunlin $version - $target"

# ---------------------------------------------------------------- build

Write-Host "==> cargo build --release -p dunlin --target $target"
cargo build --release -p dunlin --target $target
if ($LASTEXITCODE -ne 0) { Fail 'the release build failed' }

$out = Join-Path $root 'target\windows'
$stage = Join-Path $out 'Dunlin'
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force -Path $stage | Out-Null

Copy-Item "target\$target\release\dunlin.exe" (Join-Path $stage 'dunlin.exe')

# ---------------------------------------------------------------- icon

# render-icons.sh is bash + ImageMagick. On Windows that means Git Bash (which ships with
# Git for Windows) plus `magick` on PATH; if either is missing, the build still works and
# only the icon file is absent.
$ico = Join-Path $root 'assets\icons\Dunlin.ico'
if (-not (Test-Path $ico)) {
    $bash = Get-Command bash -ErrorAction SilentlyContinue
    $magick = Get-Command magick -ErrorAction SilentlyContinue
    if ($bash -and $magick) {
        Write-Host '==> rendering the icon'
        & bash ./scripts/render-icons.sh
    } else {
        Write-Host 'note: no bash+ImageMagick, so no Dunlin.ico in the package.' -ForegroundColor Yellow
        Write-Host '      Install Git for Windows and ImageMagick, or copy the .ico from a Mac/Linux run.'
    }
}
if (Test-Path $ico) {
    Copy-Item $ico (Join-Path $stage 'Dunlin.ico')
}

Copy-Item (Join-Path $root 'LICENSE') (Join-Path $stage 'LICENSE.txt')

# ---------------------------------------------------------------- archive

$zip = Join-Path $out "Dunlin-$version-x86_64.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path $stage -DestinationPath $zip
Write-Host "==> $zip"

Write-Host ''
Write-Host 'Built. This exe is unsigned, so SmartScreen will show'
Write-Host '  "Windows protected your PC" on the first run.'
Write-Host 'Click "More info" then "Run anyway" - that is normal for a self-built binary.'
Write-Host 'Code-signing needs a paid certificate and is not assumed anywhere here.'
Write-Host ''
Write-Host 'Try the fakes first - no account, no network:'
Write-Host '  target\windows\Dunlin\dunlin.exe --fake'
Write-Host ''
Write-Host 'docs\windows-build.md has the checklist of what to test and what to send back.'
