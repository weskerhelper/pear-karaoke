param([string]$RunnerRoot = $PSScriptRoot)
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
    throw 'Run this updater from the launcher folder containing vise_core.dll, plugins, and scripts.'
}

function Assert-GameClosed {
    $busy = @(Get-Process | Where-Object {
        $_.ProcessName -match 'vodka|gta|scarlett|vise|larp|kerosene' -or
        ($_.Path -and $_.Path.StartsWith($root, [StringComparison]::OrdinalIgnoreCase))
    })
    if ($busy.Count) {
        throw ('Close the game and launcher first: ' + (($busy | ForEach-Object ProcessName) -join ', '))
    }
}

Assert-GameClosed
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$headers = @{ 'User-Agent' = 'PearKaraokeUpdater'; 'Accept' = 'application/vnd.github+json';
    'X-GitHub-Api-Version' = '2022-11-28' }
$repo = 'weskerhelper/pear-karaoke'
$api = "https://api.github.com/repos/$repo/releases/latest"
Write-Host 'Checking the latest Pear Karaoke release...'
$release = Invoke-RestMethod -Uri $api -Headers $headers -TimeoutSec 15
$tag = [string]$release.tag_name
if ($tag -cnotmatch '^v\d{1,2}\.\d{1,2}\.\d{1,2}$') { throw "Unexpected release version: $tag" }
$available = [version]$tag.Substring(1)
$versionPath = Join-Path $root 'pear-karaoke-version.txt'
$installedTag = if (Test-Path -LiteralPath $versionPath) { (Get-Content -LiteralPath $versionPath -Raw).Trim() } else { 'v0.0.0' }
if ($installedTag -cnotmatch '^v\d{1,2}\.\d{1,2}\.\d{1,2}$') { throw "Unexpected installed version: $installedTag" }
if ($available -le [version]$installedTag.Substring(1)) {
    Write-Host "Pear Karaoke $installedTag is current."
    return
}

$assetName = "pear-karaoke-$($tag.Substring(1))-windows-x64.zip"
$asset = @($release.assets | Where-Object { $_.name -ceq $assetName })
if ($asset.Count -ne 1 -or [string]$asset[0].digest -cnotmatch '^sha256:[0-9a-fA-F]{64}$') {
    throw 'The official Windows ZIP or its SHA-256 digest is missing from this release.'
}
$url = "https://github.com/$repo/releases/download/$tag/$assetName"
if ([string]$asset[0].browser_download_url -cne $url) { throw 'Unexpected release download URL.' }

$tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
$temp = [IO.Path]::GetFullPath((Join-Path $tempRoot ("pear-karaoke-update-" + [guid]::NewGuid().ToString('N'))))
if (-not $temp.StartsWith($tempRoot + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Temporary update path escaped the system temporary folder.'
}
New-Item -ItemType Directory -Path $temp | Out-Null
$zipPath = Join-Path $temp $assetName
$stage = Join-Path $temp 'stage'
New-Item -ItemType Directory -Path $stage | Out-Null
try {
    Write-Host "Downloading Pear Karaoke $tag..."
    Invoke-WebRequest -Uri $url -OutFile $zipPath -UseBasicParsing -TimeoutSec 120
    $expectedDigest = ([string]$asset[0].digest).Substring(7)
    if ((Get-Sha256 $zipPath) -ine $expectedDigest) {
        throw 'The ZIP SHA-256 does not match the digest published by GitHub.'
    }

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $allowed = @('Pear Karaoke README.md', 'pear-karaoke/LICENSE', 'pear-karaoke/VISE-LICENSE.txt',
        'plugins/pear_karaoke_hud.asi', 'plugins/pear_karaoke_prototype.dll',
        'scripts/pear_karaoke_controls.luau', 'pear-karaoke-version.txt',
        'pear-karaoke-updater.ps1', 'Pear Karaoke Update.cmd',
        'pear-karaoke-uninstall.ps1', 'Pear Karaoke Uninstall.cmd')
    $seen = @{}
    $archive = [IO.Compression.ZipFile]::OpenRead($zipPath)
    try {
        foreach ($entry in $archive.Entries) {
            $name = $entry.FullName.Replace('\', '/')
            if ($name.StartsWith('/') -or $name.Contains('..') -or $name.Contains(':') -or
                $name.EndsWith('/') -or $allowed -cnotcontains $name -or $seen.ContainsKey($name)) {
                throw "Unexpected, unsafe, or duplicate ZIP entry: $name"
            }
            $seen[$name] = $true
            $output = Join-Path $stage ($name.Replace('/', [IO.Path]::DirectorySeparatorChar))
            New-Item -ItemType Directory -Force -Path (Split-Path $output) | Out-Null
            $inputStream = $entry.Open()
            $outputStream = [IO.File]::Create($output)
            try { $inputStream.CopyTo($outputStream) }
            finally { $outputStream.Dispose(); $inputStream.Dispose() }
        }
    } finally { $archive.Dispose() }
    foreach ($name in $allowed) { if (-not $seen.ContainsKey($name)) { throw "ZIP is missing $name" } }
    $packageVersion = (Get-Content -LiteralPath (Join-Path $stage 'pear-karaoke-version.txt') -Raw).Trim()
    if ($packageVersion -cne $tag) { throw 'ZIP version does not match its GitHub release.' }

    Assert-GameClosed
    $backup = Join-Path $root ("pear-karaoke-backups\" + (Get-Date -Format 'yyyyMMdd-HHmmss') + '-' +
        [guid]::NewGuid().ToString('N').Substring(0,8))
    $plan = @()
    foreach ($name in $allowed) {
        $relative = $name.Replace('/', [IO.Path]::DirectorySeparatorChar)
        $destination = Join-Path $root $relative
        if ($name -ceq 'Pear Karaoke Update.cmd' -and (Test-Path -LiteralPath $destination)) { continue }
        $plan += [pscustomobject]@{ Name=$name; Path=$destination;
            Source=(Join-Path $stage $relative); Backup=(Join-Path $backup $relative);
            HadFile=(Test-Path -LiteralPath $destination -PathType Leaf) }
    }
    # Finish and verify every backup before changing any installed file.
    foreach ($item in $plan) {
        if (-not $item.HadFile) { continue }
        New-Item -ItemType Directory -Force -Path (Split-Path $item.Backup) | Out-Null
        Copy-Item -LiteralPath $item.Path -Destination $item.Backup -Force
        if ((Get-Sha256 $item.Path) -ne (Get-Sha256 $item.Backup)) {
            throw "Backup verification failed: $($item.Name)"
        }
    }
    Assert-GameClosed
    $applied = @()
    try {
        foreach ($item in $plan) {
            $applied += $item
            New-Item -ItemType Directory -Force -Path (Split-Path $item.Path) | Out-Null
            Copy-Item -LiteralPath $item.Source -Destination $item.Path -Force
            if ((Get-Sha256 $item.Source) -ne (Get-Sha256 $item.Path)) {
                throw "Install verification failed: $($item.Name)"
            }
        }
    } catch {
        foreach ($item in ($applied | Sort-Object -Property Path -Descending)) {
            if ($item.HadFile) { Copy-Item -LiteralPath $item.Backup -Destination $item.Path -Force }
            else { Remove-Item -LiteralPath $item.Path -Force -ErrorAction SilentlyContinue }
        }
        throw
    }
    Write-Host "Installed Pear Karaoke $tag. Backup: $backup"
    Write-Host 'Start the launcher and game to use the update.'
} finally {
    Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
}
