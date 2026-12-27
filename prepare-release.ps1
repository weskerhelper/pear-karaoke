$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$stage = [System.IO.Path]::GetFullPath((Join-Path $root 'release-prep\github-source'))
$releaseRoot = [System.IO.Path]::GetFullPath((Join-Path $root 'release-prep'))
if (-not $stage.StartsWith($releaseRoot.TrimEnd('\') + '\', [System.StringComparison]::OrdinalIgnoreCase)) {
    throw 'Source staging path escaped release-prep.'
}
if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }

# Only these source files are eligible for the GitHub repository snapshot.
$files = @(
    '.gitignore', 'README.md', 'LICENSE', 'THIRD_PARTY_NOTICES.md',
    'Cargo.toml', 'Cargo.lock', 'build-hud.cmd', 'build-player-zip.ps1', 'prepare-release.ps1',
    'pear-karaoke-version.txt', 'pear-karaoke-updater.ps1', 'Pear Karaoke Update.cmd',
    'pear-karaoke-uninstall.ps1', 'Pear Karaoke Uninstall.cmd',
    'tests\test-updater.ps1', 'tests\test-uninstall.ps1',
    'src\lib.rs', 'src\lyrics.rs', 'src\main.rs',
    'hud\pear_karaoke_hud.cpp',
    'scripts\pear_karaoke_controls.luau',
    'third_party\vise.h', 'third_party\VISE-LICENSE.txt',
    'package\README.md',
    '.github\ISSUE_TEMPLATE\config.yml',
    '.github\ISSUE_TEMPLATE\bug-report.yml',
    '.github\ISSUE_TEMPLATE\feature-request.yml'
)
foreach ($relative in $files) {
    $source = Join-Path $root $relative
    if (-not (Test-Path -LiteralPath $source -PathType Leaf)) { throw "Missing $relative" }
    $destination = Join-Path $stage $relative
    New-Item -ItemType Directory -Force -Path (Split-Path $destination) | Out-Null
    Copy-Item -LiteralPath $source -Destination $destination
}
$actual = @(Get-ChildItem -LiteralPath $stage -Recurse -File | ForEach-Object {
    $_.FullName.Substring($stage.Length + 1).Replace('\', '/') } | Sort-Object)
$expected = @($files | ForEach-Object { $_.Replace('\', '/') } | Sort-Object)
if (@(Compare-Object -ReferenceObject $expected -DifferenceObject $actual).Count -ne 0 -or
    @($actual | Where-Object { $_ -match '(^|/)(target|build)/|\.exe$|\.pdb$|build_script' }).Count -ne 0) {
    throw 'Source snapshot contains an unexpected or build-only file.'
}

& (Join-Path $root 'build-player-zip.ps1')
$version = (Get-Content -LiteralPath (Join-Path $root 'pear-karaoke-version.txt') -Raw).Trim().Substring(1)
$zipName = "pear-karaoke-$version-windows-x64.zip"
$zip = Join-Path $root ("release-prep\" + $zipName)
$hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash
Set-Content -LiteralPath (Join-Path $root 'release-prep\SHA256SUMS.txt') -Value "$hash  $zipName" -Encoding ascii
Write-Output "GitHub source snapshot: $stage"
