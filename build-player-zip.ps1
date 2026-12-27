$ErrorActionPreference = 'Stop'

$root = $PSScriptRoot
$tag = (Get-Content -LiteralPath (Join-Path $root 'pear-karaoke-version.txt') -Raw).Trim()
if ($tag -cnotmatch '^v\d{1,2}\.\d{1,2}\.\d{1,2}$') { throw 'Invalid Karaoke release version.' }
$version = $tag.Substring(1)
$parts = $version.Split('.')
$encoded = [int]$parts[0] * 10000 + [int]$parts[1] * 100 + [int]$parts[2]
$cargo = Get-Content -LiteralPath (Join-Path $root 'Cargo.toml') -Raw
$hud = Get-Content -LiteralPath (Join-Path $root 'hud\pear_karaoke_hud.cpp') -Raw
if ($cargo -notmatch ('(?m)^version = "' + [regex]::Escape($version) + '"\r?$') -or
    $hud -notmatch ('view\("' + [regex]::Escape($version) + '"\)') -or
    $hud -notmatch ('installed_version = ' + $encoded + '\s*;')) {
    throw 'Cargo, HUD, update check, and package release versions do not match.'
}

$files = [ordered]@{
    'package\README.md' = 'Pear Karaoke README.md'
    'LICENSE' = 'pear-karaoke/LICENSE'
    'third_party\VISE-LICENSE.txt' = 'pear-karaoke/VISE-LICENSE.txt'
    'build\plugins\pear_karaoke_hud.asi' = 'plugins/pear_karaoke_hud.asi'
    'build\plugins\pear_karaoke_prototype.dll' = 'plugins/pear_karaoke_prototype.dll'
    'scripts\pear_karaoke_controls.luau' = 'scripts/pear_karaoke_controls.luau'
    'pear-karaoke-version.txt' = 'pear-karaoke-version.txt'
    'pear-karaoke-updater.ps1' = 'pear-karaoke-updater.ps1'
    'Pear Karaoke Update.cmd' = 'Pear Karaoke Update.cmd'
    'pear-karaoke-uninstall.ps1' = 'pear-karaoke-uninstall.ps1'
    'Pear Karaoke Uninstall.cmd' = 'Pear Karaoke Uninstall.cmd'
}
$outDir = Join-Path $root 'release-prep'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
$out = Join-Path $outDir "pear-karaoke-$version-windows-x64.zip"
if (Test-Path -LiteralPath $out) { Remove-Item -LiteralPath $out -Force }

Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [System.IO.Compression.ZipFile]::Open($out, [System.IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($entry in $files.GetEnumerator()) {
        $source = Join-Path $root $entry.Key
        if (-not (Test-Path -LiteralPath $source -PathType Leaf)) { throw "Missing $($entry.Key)" }
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
            $archive, $source, $entry.Value, [System.IO.Compression.CompressionLevel]::Optimal) | Out-Null
    }
} finally { $archive.Dispose() }

$check = [System.IO.Compression.ZipFile]::OpenRead($out)
try {
    $actual = @($check.Entries | ForEach-Object { $_.FullName.Replace('\', '/') } | Sort-Object)
    $expected = @($files.Values | ForEach-Object { $_.Replace('\', '/') } | Sort-Object)
    if (@(Compare-Object -ReferenceObject $expected -DifferenceObject $actual).Count -ne 0 -or
        @($actual | Where-Object { $_ -match '(^|/)(target|build)/|\.exe$|\.pdb$|build_script' }).Count -ne 0) {
        throw 'Player ZIP contains an unexpected or build-only file.'
    }
} finally { $check.Dispose() }
Get-FileHash -LiteralPath $out -Algorithm SHA256 | Select-Object Path,Hash
