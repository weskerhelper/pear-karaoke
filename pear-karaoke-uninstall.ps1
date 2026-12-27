param([string]$RunnerRoot = $PSScriptRoot, [switch]$LaunchedFromCmd)
$ErrorActionPreference = 'Stop'

function Get-Sha256([string]$Path) {
    $stream = [IO.File]::OpenRead($Path)
    $hasher = [Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($hasher.ComputeHash($stream)).Replace('-', '') }
    finally { $hasher.Dispose(); $stream.Dispose() }
}

$root = [IO.Path]::GetFullPath($RunnerRoot)
if (-not (Test-Path -LiteralPath (Join-Path $root 'vise_core.dll') -PathType Leaf) -or
    -not (Test-Path -LiteralPath (Join-Path $root 'plugins') -PathType Container) -or
    -not (Test-Path -LiteralPath (Join-Path $root 'scripts') -PathType Container)) {
    throw 'Run this uninstaller from the launcher folder containing vise_core.dll, plugins, and scripts.'
}

$busy = @(Get-Process | Where-Object {
    $_.ProcessName -match 'vodka|gta|scarlett|vise|larp|kerosene' -or
    ($_.Path -and $_.Path.StartsWith($root, [StringComparison]::OrdinalIgnoreCase))
})
if ($busy.Count) {
    throw ('Close the game and launcher first: ' + (($busy | ForEach-Object ProcessName) -join ', '))
}

# Only Pear Karaoke files, including its generated setting and a legacy README.
$files = @('plugins\pear_karaoke_hud.asi', 'plugins\pear_karaoke_prototype.dll',
    'scripts\pear_karaoke_controls.luau', 'scripts\.data\pear_karaoke_controls.json',
    'pear-karaoke-version.txt', 'pear-karaoke-updater.ps1', 'Pear Karaoke Update.cmd',
    'pear-karaoke-uninstall.ps1', 'Pear Karaoke Uninstall.cmd',
    'Pear Karaoke README.md', 'pear-karaoke\README.md',
    'pear-karaoke\LICENSE', 'pear-karaoke\VISE-LICENSE.txt')
$present = @($files | Where-Object { Test-Path -LiteralPath (Join-Path $root $_) -PathType Leaf })
if (-not $present.Count) { Write-Host 'No Pear Karaoke files found.'; return }

$backup = Join-Path $root ("pear-karaoke-backups\uninstall-" +
    (Get-Date -Format 'yyyyMMdd-HHmmss') + '-' + [guid]::NewGuid().ToString('N').Substring(0,8))
foreach ($name in $present) {
    $source = [IO.Path]::GetFullPath((Join-Path $root $name))
    if (-not $source.StartsWith($root.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) {
        throw "File escaped the launcher folder: $name"
    }
    $saved = Join-Path $backup $name
    New-Item -ItemType Directory -Force -Path (Split-Path $saved) | Out-Null
    Copy-Item -LiteralPath $source -Destination $saved -Force
    if ((Get-Sha256 $source) -ne (Get-Sha256 $saved)) {
        throw "Backup verification failed: $name"
    }
}

$toRemove = if ($LaunchedFromCmd) {
    @($present | Where-Object { $_ -cne 'Pear Karaoke Uninstall.cmd' })
} else { $present }
$removed = @()
try {
    foreach ($name in $toRemove) {
        $target = Join-Path $root $name
        Remove-Item -LiteralPath $target -Force
        if (Test-Path -LiteralPath $target) { throw "Could not remove $name" }
        $removed += $name
    }
} catch {
    foreach ($name in $removed) {
        $target = Join-Path $root $name
        New-Item -ItemType Directory -Force -Path (Split-Path $target) | Out-Null
        Copy-Item -LiteralPath (Join-Path $backup $name) -Destination $target -Force
    }
    throw
}
$docs = Join-Path $root 'pear-karaoke'
if ((Test-Path -LiteralPath $docs -PathType Container) -and
    -not @(Get-ChildItem -LiteralPath $docs -Force).Count) {
    Remove-Item -LiteralPath $docs
}
Write-Host "Removed $($removed.Count) Pear Karaoke files. Backup: $backup"
Write-Host 'Pear Music and VISE were left in place.'
