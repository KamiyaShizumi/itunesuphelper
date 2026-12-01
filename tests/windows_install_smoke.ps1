# SPDX-License-Identifier: GPL-3.0-or-later

param (
    [Parameter(Mandatory)][string]$FirstSetup,
    [Parameter(Mandatory)][string]$UpdatedSetup,
    [Parameter(Mandatory)][string]$AudioFixture
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$work = (Resolve-Path -LiteralPath (Join-Path $root '.work')).Path
$first = (Resolve-Path -LiteralPath $FirstSetup).Path
$updated = (Resolve-Path -LiteralPath $UpdatedSetup).Path
$source = (Resolve-Path -LiteralPath $AudioFixture).Path
foreach ($inputPath in @($first, $updated, $source)) {
    if (-not $inputPath.StartsWith($work + '\', [StringComparison]::OrdinalIgnoreCase)) {
        throw "Use project-local test inputs from .work."
    }
}
$appName = 'iTunes Upload Helper'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\org.kamiyashizumi.itunes-upload-helper'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) "$appName.lnk"
if ((Test-Path -LiteralPath $key) -or (Test-Path -LiteralPath $shortcut)) {
    throw "An existing application registration or shortcut must be left in place."
}
$prefix = Join-Path $work ('install-qa-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $prefix | Out-Null
$destination = Join-Path $prefix ('Unicode ' + [char]0x5b89 + [char]0x88c5)
$program = Join-Path $destination 'program'
$data = Join-Path $destination 'data'
$uninstaller = Join-Path $program 'Uninstall.exe'

function Invoke-Silent([string]$Executable, [string]$Arguments) {
    $launch = @{
        FilePath = $Executable
        ArgumentList = $Arguments
        WorkingDirectory = $prefix
        PassThru = $true
        Wait = $true
        WindowStyle = 'Hidden'
    }
    return (Start-Process @launch).ExitCode
}

function Assert-Installed([string]$Setup) {
    $expected = (Get-Item -LiteralPath $Setup).VersionInfo.ProductVersion
    $registration = Get-ItemProperty -LiteralPath $key
    if ($registration.DisplayVersion -ne $expected -or $registration.InstallLocation -ne $destination) {
        throw 'Installed application registration does not match the installer.'
    }
    $app = Get-Item -LiteralPath (Join-Path $program 'iTunesUploadHelper.exe')
    if ($app.VersionInfo.FileVersion -ne $expected -or
        -not (Test-Path -LiteralPath $uninstaller) -or
        -not (Test-Path -LiteralPath $shortcut)) {
        throw 'The executable, dedicated uninstaller or shortcut was not installed.'
    }
}

if ((Invoke-Silent $first "/S /D=$destination") -ne 0) {
    throw "Initial install failed. Inspect $destination."
}
Assert-Installed $first
"PASS install, registered version, shortcut, dedicated uninstaller: $destination"

$settings = Join-Path $data 'settings.json'
[IO.File]::WriteAllText($settings, '{"revision":1,"language":"en","automatic_preset":true,"output_directory":null}', [Text.UTF8Encoding]::new($false))
$unknown = Join-Path $data 'user-kept.txt'
[IO.File]::WriteAllText($unknown, 'test fixture owned by the user', [Text.UTF8Encoding]::new($false))
$output = Join-Path $destination 'user-export.m4a'
Copy-Item -LiteralPath $source -Destination $output
$hashes = @(Get-FileHash -LiteralPath $settings,$unknown,$output | Select-Object -ExpandProperty Hash)

$active = [IO.File]::Open((Join-Path $data 'instance.lock'), 'Open', 'ReadWrite', 'None')
try {
    Invoke-Silent $uninstaller '/S' | Out-Null
    Assert-Installed $first
} finally {
    $active.Dispose()
}
"PASS busy uninstall preserved the existing installation"

if ((Invoke-Silent $updated "/S /D=$destination") -ne 0) {
    throw "Upgrade failed. Inspect $destination."
}
Assert-Installed $updated
if (Compare-Object $hashes @(Get-FileHash -LiteralPath $settings,$unknown,$output | Select-Object -ExpandProperty Hash)) {
    throw 'Upgrade changed settings or a user file.'
}
"PASS upgrade preserved settings and user files"

if ((Invoke-Silent $first "/S /D=$destination") -eq 0) {
    throw 'An earlier build replaced the active build.'
}
Assert-Installed $updated
"PASS older installer was rejected"

Invoke-Silent $uninstaller '/S' | Out-Null
if ((Test-Path -LiteralPath $key) -or (Test-Path -LiteralPath $shortcut) -or
    (Test-Path -LiteralPath (Join-Path $program 'iTunesUploadHelper.exe'))) {
    throw 'Uninstall left the executable or its registered entries.'
}
if (Compare-Object $hashes @(Get-FileHash -LiteralPath $settings,$unknown,$output | Select-Object -ExpandProperty Hash)) {
    throw 'Default uninstall changed settings or a user file.'
}
"PASS default uninstall removed program and registration and preserved user files"
