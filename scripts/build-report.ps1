# Writes dunlin-build-report.txt on Windows: one file the owner can paste into Discord.
# The PowerShell twin of scripts/build-report.sh, with the same contents and the same
# deliberate omissions.
#
#   powershell -ExecutionPolicy Bypass -File scripts\build-report.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\build-report.ps1 -Release
#
# What deliberately does NOT go in: no environment dump, no user profile path, no tokens,
# no Credential Manager contents, no account name. The OS and CPU lines come from CIM and
# do not include the machine name.

param([switch]$Release)

$ErrorActionPreference = 'Continue'

$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $root

$report = Join-Path $root 'dunlin-build-report.txt'
$log = [System.IO.Path]::GetTempFileName()
$mode = if ($Release) { 'release' } else { 'check' }

function Add-Line($text) { Add-Content -Path $report -Value $text }

Set-Content -Path $report -Value 'Dunlin build report'
Add-Line "mode: $mode"
Add-Line ''
Add-Line '--- machine ---'
try {
    $os = Get-CimInstance Win32_OperatingSystem
    Add-Line ("windows: {0} (build {1})" -f $os.Caption, $os.BuildNumber)
    Add-Line ("arch: {0}" -f $env:PROCESSOR_ARCHITECTURE)
    $cpu = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name
    Add-Line "cpu: $cpu"
} catch {
    Add-Line "windows: could not read CIM ($($_.Exception.Message))"
}
Add-Line ("powershell: {0}" -f $PSVersionTable.PSVersion)
Add-Line ''
Add-Line '--- toolchain ---'
foreach ($pair in @(@('rustc', 'rustc --version'), @('cargo', 'cargo --version'))) {
    $value = try { & $pair[0] --version 2>&1 | Out-String } catch { 'not found' }
    Add-Line ("{0}: {1}" -f $pair[0], $value.Trim())
}
if (Get-Command rustup -ErrorAction SilentlyContinue) {
    Add-Line ("rustup: {0}" -f ((rustup --version 2>&1 | Select-Object -First 1) -join ''))
    Add-Line 'installed targets:'
    rustup target list --installed 2>&1 | ForEach-Object { Add-Line "  $_" }
} else {
    Add-Line 'rustup: not installed'
}
$linker = if (Get-Command link.exe -ErrorAction SilentlyContinue) { 'on PATH' } else { 'NOT on PATH' }
Add-Line "msvc link.exe: $linker"
Add-Line ''
Add-Line '--- git ---'
Add-Line ("commit: {0}" -f (git rev-parse --short HEAD 2>&1))
Add-Line ("branch: {0}" -f (git rev-parse --abbrev-ref HEAD 2>&1))
Add-Line ("dirty files: {0}" -f ((git status --porcelain 2>&1 | Measure-Object).Count))
Add-Line ''

if ($Release) {
    $arguments = @('build', '--release', '-p', 'dunlin')
} else {
    $arguments = @('check', '-p', 'dunlin', '--all-targets')
}
Add-Line ("--- cargo {0} ---" -f ($arguments -join ' '))
Write-Host ("running: cargo {0}" -f ($arguments -join ' '))

$started = Get-Date
& cargo @arguments *> $log
$status = $LASTEXITCODE
$elapsed = [int]((Get-Date) - $started).TotalSeconds

Add-Line "exit status: $status after ${elapsed}s"
Add-Line ''

$lines = @(Get-Content -Path $log -ErrorAction SilentlyContinue)
if ($status -eq 0) {
    Add-Line 'RESULT: SUCCESS'
    Add-Line ''
    Add-Line 'last 20 lines:'
    $lines | Select-Object -Last 20 | ForEach-Object { Add-Line $_ }
} else {
    Add-Line 'RESULT: FAILED'
    Add-Line ''
    $firstIndex = -1
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match '^error') { $firstIndex = $i; break }
    }
    if ($firstIndex -ge 0) {
        Add-Line ("first error, from line {0} (80 lines):" -f ($firstIndex + 1))
        $lines[$firstIndex..([Math]::Min($firstIndex + 79, $lines.Count - 1))] |
            ForEach-Object { Add-Line $_ }
    } else {
        Add-Line "no line starting with 'error'; first 80 lines of the output:"
        $lines | Select-Object -First 80 | ForEach-Object { Add-Line $_ }
    }
    Add-Line ''
    Add-Line 'last 20 lines:'
    $lines | Select-Object -Last 20 | ForEach-Object { Add-Line $_ }
}

Remove-Item -Force $log -ErrorAction SilentlyContinue

Write-Host ''
Write-Host "wrote $report"
if ($status -eq 0) {
    Write-Host 'the build succeeded; paste the file anyway so the versions are on record'
} else {
    Write-Host 'the build FAILED; paste the whole file'
}
exit $status
