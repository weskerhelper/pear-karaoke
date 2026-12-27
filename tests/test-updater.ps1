$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$zipName = 'pear-karaoke-0.1.0-windows-x64.zip'
$zipPath = Join-Path $root ("release-prep\" + $zipName)
$zipHash = (Get-FileHash -LiteralPath $zipPath -Algorithm SHA256).Hash
$fixture = [IO.Path]::GetFullPath((Join-Path $root ("build\updater-test-" + [guid]::NewGuid().ToString('N'))))
$buildRoot = [IO.Path]::GetFullPath((Join-Path $root 'build')).TrimEnd('\')
if (-not $fixture.StartsWith($buildRoot + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Test fixture escaped the build folder.'
}
$runner = Join-Path $fixture 'runner'
New-Item -ItemType Directory -Force -Path (Join-Path $runner 'plugins'),(Join-Path $runner 'scripts') | Out-Null
Set-Content -LiteralPath (Join-Path $runner 'vise_core.dll') -Value 'test host'
Set-Content -LiteralPath (Join-Path $runner 'plugins\pear_karaoke_hud.asi') -Value 'old karaoke plugin'
Set-Content -LiteralPath (Join-Path $runner 'plugins\ytm_pear_radio.asi') -Value 'leave Pear Music alone'
Set-Content -LiteralPath (Join-Path $runner 'pear-karaoke-version.txt') -Value 'v0.0.0'
$oldHash = (Get-FileHash -LiteralPath (Join-Path $runner 'plugins\pear_karaoke_hud.asi')).Hash
$pearHash = (Get-FileHash -LiteralPath (Join-Path $runner 'plugins\ytm_pear_radio.asi')).Hash

$global:pearTestZipPath = $zipPath
$global:pearTestDigest = $zipHash
$global:pearTestZipName = $zipName
function Invoke-RestMethod {
    param([string]$Uri, $Headers, [int]$TimeoutSec)
    $url = "https://github.com/weskerhelper/pear-karaoke/releases/download/v0.1.0/$global:pearTestZipName"
    return [pscustomobject]@{ tag_name = 'v0.1.0'; assets = @([pscustomobject]@{
        name = $global:pearTestZipName; digest = "sha256:$global:pearTestDigest"; browser_download_url = $url }) }
}
function Invoke-WebRequest {
    param([string]$Uri, [string]$OutFile, [switch]$UseBasicParsing, [int]$TimeoutSec)
    Copy-Item -LiteralPath $global:pearTestZipPath -Destination $OutFile
}

try {
    & (Join-Path $root 'pear-karaoke-updater.ps1') -RunnerRoot $runner
    if ((Get-Content -LiteralPath (Join-Path $runner 'pear-karaoke-version.txt') -Raw).Trim() -ne 'v0.1.0') {
        throw 'Updater did not install the release version.'
    }
    if ((Get-FileHash -LiteralPath (Join-Path $runner 'plugins\pear_karaoke_hud.asi')).Hash -ne
        (Get-FileHash -LiteralPath (Join-Path $root 'build\plugins\pear_karaoke_hud.asi')).Hash) {
        throw 'Updater installed the wrong Karaoke plugin.'
    }
    if ((Get-FileHash -LiteralPath (Join-Path $runner 'plugins\ytm_pear_radio.asi')).Hash -ne $pearHash) {
        throw 'Updater changed Pear Music.'
    }
    $backups = @(Get-ChildItem -LiteralPath (Join-Path $runner 'pear-karaoke-backups') -Directory)
    if ($backups.Count -ne 1 -or
        (Get-FileHash -LiteralPath (Join-Path $backups[0].FullName 'plugins\pear_karaoke_hud.asi')).Hash -ne $oldHash) {
        throw 'Updater did not preserve the old Karaoke plugin.'
    }

    $installedHash = (Get-FileHash -LiteralPath (Join-Path $runner 'plugins\pear_karaoke_hud.asi')).Hash
    Set-Content -LiteralPath (Join-Path $runner 'pear-karaoke-version.txt') -Value 'v0.0.0'
    $global:pearTestDigest = '0' * 64
    $refused = $false
    try { & (Join-Path $root 'pear-karaoke-updater.ps1') -RunnerRoot $runner }
    catch { $refused = $_.Exception.Message -like '*SHA-256*' }
    if (-not $refused -or
        (Get-FileHash -LiteralPath (Join-Path $runner 'plugins\pear_karaoke_hud.asi')).Hash -ne $installedHash) {
        throw 'Updater did not refuse a mismatched digest safely.'
    }
    Write-Output 'PASS: local update, backup, Pear Music isolation, and digest rejection'
} finally {
    Remove-Item -LiteralPath $fixture -Recurse -Force
    Remove-Variable -Name pearTestZipPath,pearTestDigest,pearTestZipName -Scope Global -ErrorAction SilentlyContinue
}
