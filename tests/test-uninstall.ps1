$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$fixture = [IO.Path]::GetFullPath((Join-Path $root ("build\uninstall-test-" + [guid]::NewGuid().ToString('N'))))
$buildRoot = [IO.Path]::GetFullPath((Join-Path $root 'build')).TrimEnd('\')
if (-not $fixture.StartsWith($buildRoot + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Test fixture escaped the build folder.'
}
$runner = Join-Path $fixture 'runner'
New-Item -ItemType Directory -Force -Path (Join-Path $runner 'plugins'),(Join-Path $runner 'scripts\.data') | Out-Null
Set-Content -LiteralPath (Join-Path $runner 'vise_core.dll') -Value 'test host'
Set-Content -LiteralPath (Join-Path $runner 'plugins\ytm_pear_radio.asi') -Value 'leave Pear Music alone'
Set-Content -LiteralPath (Join-Path $runner 'scripts\.data\pear_karaoke_controls.json') -Value '{"enabled":true}'
$pearHash = (Get-FileHash -LiteralPath (Join-Path $runner 'plugins\ytm_pear_radio.asi')).Hash
$zip = Join-Path $root 'release-prep\pear-karaoke-0.1.0-windows-x64.zip'
Expand-Archive -LiteralPath $zip -DestinationPath $runner
$files = @('plugins\pear_karaoke_hud.asi', 'plugins\pear_karaoke_prototype.dll',
    'scripts\pear_karaoke_controls.luau', 'scripts\.data\pear_karaoke_controls.json',
    'pear-karaoke-version.txt', 'pear-karaoke-updater.ps1', 'Pear Karaoke Update.cmd',
    'pear-karaoke-uninstall.ps1', 'Pear Karaoke Uninstall.cmd',
    'Pear Karaoke README.md', 'pear-karaoke\LICENSE', 'pear-karaoke\VISE-LICENSE.txt')
try {
    foreach ($name in $files) {
        if (-not (Test-Path -LiteralPath (Join-Path $runner $name) -PathType Leaf)) {
            throw "Fixture missing $name"
        }
    }
    $command = '"' + (Join-Path $runner 'Pear Karaoke Uninstall.cmd') + '"'
    $commandOutput = @('' | & $env:ComSpec /d /c $command 2>&1)
    if ($LASTEXITCODE -ne 0) { throw ('Uninstall command failed: ' + ($commandOutput -join ' ')) }
    for ($i = 0; $i -lt 30 -and (Test-Path -LiteralPath (Join-Path $runner 'Pear Karaoke Uninstall.cmd')); $i++) {
        Start-Sleep -Milliseconds 100
    }
    foreach ($name in $files) {
        if (Test-Path -LiteralPath (Join-Path $runner $name)) {
            throw ("Uninstall left $name. Command output: " + ($commandOutput -join ' '))
        }
    }
    if ((Get-FileHash -LiteralPath (Join-Path $runner 'plugins\ytm_pear_radio.asi')).Hash -ne $pearHash) {
        throw 'Uninstall changed Pear Music.'
    }
    $backups = @(Get-ChildItem -LiteralPath (Join-Path $runner 'pear-karaoke-backups') -Directory)
    if ($backups.Count -ne 1) { throw 'Uninstall did not create one backup.' }
    foreach ($name in $files) {
        if (-not (Test-Path -LiteralPath (Join-Path $backups[0].FullName $name) -PathType Leaf)) {
            throw "Backup missing $name"
        }
    }
    Write-Output 'PASS: Karaoke files and saved setting removed, backup complete, Pear Music unchanged'
} finally {
    Remove-Item -LiteralPath $fixture -Recurse -Force
}
