#requires -Version 5.1
<#
.SYNOPSIS
    Builds the RBRi18n-rust release package zip.

.DESCRIPTION
    Mirrors the layout of the original C++ Package.cmd:

        Release\Package\Plugins\RBRi18n-rust.dll
        Release\Package\RBRi18n-rust\Translation.*.json
        Release\RBRi18n-rust-v<Version>.zip   (root entries: Plugins/ and RBRi18n-rust/)

    The old Release\Package directory is deleted and recreated on every run,
    so the script is safe to run repeatedly.  The generated zip is re-opened
    and its entries are verified before the script reports success.

    The translation resources are copied from <project root>\RBRi18n-rust.  Only
    Translation.*.json files are packaged; no sources, build scripts or docs
    are put inside the RBRi18n-rust/ runtime folder.

.PARAMETER Version
    Version string used in the zip name.  Defaults to 1.2.1 (keep in sync with
    Cargo.toml).  A leading "v" is stripped.

.PARAMETER SkipBuild
    Use the existing staged Release\RBRi18n-rust.dll instead of running
    scripts\build.ps1 first.

.PARAMETER OutputDir
    Output root for Package\ and the zip.  Defaults to <project root>\Release.
    A relative path is resolved against the project root.

.EXAMPLE
    pwsh -File scripts\package.ps1 -Version 1.2.1
    pwsh -File scripts\package.ps1 -Version 1.2.1 -SkipBuild
#>
[CmdletBinding()]
param(
    [string]$Version = '1.2.1',

    [switch]$SkipBuild,

    [string]$OutputDir = ''
)

$ErrorActionPreference = 'Stop'

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$Target = 'i686-pc-windows-msvc'
$PluginName = 'RBRi18n-rust'
$CargoToml = Join-Path $ProjectRoot 'Cargo.toml'
$DllSource = Join-Path $ProjectRoot ("Release\{0}.dll" -f $PluginName)
$ResourceDir = Join-Path $ProjectRoot $PluginName

function Write-Step([string]$Message) {
    Write-Host "==> $Message" -ForegroundColor Cyan
}

function Fail([string]$Message) {
    Write-Host "ERROR: $Message" -ForegroundColor Red
    exit 1
}

# --- Arguments / paths ---------------------------------------------------------

$Version = $Version.Trim()
if ($Version -match '^[vV](?=\d)') {
    $Version = $Version.Substring(1)
}
if ($Version -notmatch '^[0-9A-Za-z][0-9A-Za-z._-]*$') {
    Fail "Invalid -Version '$Version'. Use a plain version such as 1.1.0."
}

if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $outRoot = Join-Path $ProjectRoot 'Release'
}
elseif ([System.IO.Path]::IsPathRooted($OutputDir)) {
    $outRoot = [System.IO.Path]::GetFullPath($OutputDir)
}
else {
    $outRoot = [System.IO.Path]::GetFullPath((Join-Path $ProjectRoot $OutputDir))
}
$outRoot = [System.IO.Path]::GetFullPath($outRoot).TrimEnd('\', '/')

$packageDir = [System.IO.Path]::GetFullPath((Join-Path $outRoot 'Package'))
$zipPath = [System.IO.Path]::GetFullPath((Join-Path $outRoot ("{0}-v{1}.zip" -f $PluginName, $Version)))
$pluginsDir = Join-Path $packageDir 'Plugins'
$i18nDir = Join-Path $packageDir $PluginName

# Safety: the only directory this script deletes is <OutputDir>\Package.
if ([System.IO.Path]::GetFileName($packageDir) -ne 'Package' -or
    -not $packageDir.StartsWith($outRoot + '\', [System.StringComparison]::OrdinalIgnoreCase)) {
    Fail "Refusing to clean up an unexpected package directory: $packageDir"
}

Write-Host ("=== {0} v{1} Packager ===" -f $PluginName, $Version)

# --- Build --------------------------------------------------------------------

if (-not $SkipBuild) {
    if (-not (Test-Path -LiteralPath $CargoToml -PathType Leaf)) {
        Fail "Cargo.toml not found at $CargoToml. Run this script from the RBRi18n-rust project."
    }
    Write-Step 'Building the release DLL (scripts\build.ps1 -Configuration Release)...'
    & (Join-Path $PSScriptRoot 'build.ps1') -Configuration Release
    if ($LASTEXITCODE -ne 0) {
        Fail "Build failed (exit code $LASTEXITCODE). Package was not produced."
    }
}

if (-not (Test-Path -LiteralPath $DllSource -PathType Leaf)) {
    Fail ("Release DLL not found: {0}`nRun scripts\build.ps1 first, or omit -SkipBuild." -f $DllSource)
}

# --- Collect resources ----------------------------------------------------------

if (-not (Test-Path -LiteralPath $ResourceDir -PathType Container)) {
    Fail "Translation resource directory not found: $ResourceDir"
}

$resourceFiles = @(Get-ChildItem -LiteralPath $ResourceDir -File -Filter 'Translation.*.json' | Sort-Object Name)
if ($resourceFiles.Count -eq 0) {
    Fail "No Translation.*.json files found in $ResourceDir"
}

# --- Rebuild Release\Package ----------------------------------------------------

if (Test-Path -LiteralPath $packageDir) {
    Write-Step "Removing old $packageDir"
    Remove-Item -LiteralPath $packageDir -Recurse -Force
}
New-Item -ItemType Directory -Path $pluginsDir -Force | Out-Null
New-Item -ItemType Directory -Path $i18nDir -Force | Out-Null

Copy-Item -LiteralPath $DllSource -Destination (Join-Path $pluginsDir "$PluginName.dll") -Force
foreach ($file in $resourceFiles) {
    Copy-Item -LiteralPath $file.FullName -Destination (Join-Path $i18nDir $file.Name) -Force
}

# --- Create the zip --------------------------------------------------------------

Add-Type -AssemblyName System.IO.Compression.FileSystem

if (Test-Path -LiteralPath $zipPath) {
    Remove-Item -LiteralPath $zipPath -Force
}

[System.IO.Compression.ZipFile]::CreateFromDirectory(
    $packageDir,
    $zipPath,
    [System.IO.Compression.CompressionLevel]::Optimal,
    $false)

if (-not (Test-Path -LiteralPath $zipPath -PathType Leaf)) {
    Fail "Zip was not created: $zipPath"
}

# --- Verify the zip contents -----------------------------------------------------

$expected = [System.Collections.Generic.List[string]]::new()
$expected.Add("Plugins/$PluginName.dll")
foreach ($file in $resourceFiles) {
    $expected.Add("$PluginName/" + $file.Name)
}

$actual = [System.Collections.Generic.List[string]]::new()
$dllSizeInZip = -1L
$zip = [System.IO.Compression.ZipFile]::OpenRead($zipPath)
try {
    foreach ($entry in $zip.Entries) {
        # Directory entries (if any) end with '/'.
        if ($entry.FullName.EndsWith('/')) { continue }
        $name = $entry.FullName -replace '\\', '/'
        $actual.Add($name)
        if ($name -eq "Plugins/$PluginName.dll") {
            $dllSizeInZip = $entry.Length
        }
    }
}
finally {
    $zip.Dispose()
}

$missing = @($expected | Where-Object { $actual -notcontains $_ })
$unexpected = @($actual | Where-Object { $expected -notcontains $_ })

if ($missing.Count -gt 0) {
    Fail ("Zip verification failed; missing entries: {0}" -f ($missing -join ', '))
}
if ($unexpected.Count -gt 0) {
    Fail ("Zip verification failed; unexpected entries: {0}" -f ($unexpected -join ', '))
}

$dllInfo = Get-Item -LiteralPath $DllSource
if ($dllSizeInZip -ne $dllInfo.Length) {
    Fail ("Zip verification failed; Plugins/$PluginName.dll is {0} bytes in the zip but {1} bytes on disk." -f $dllSizeInZip, $dllInfo.Length)
}

$zipFile = Get-Item -LiteralPath $zipPath
Write-Host ''
Write-Host 'Package succeeded.' -ForegroundColor Green
Write-Host ("  Version : {0}" -f $Version)
Write-Host ("  Package : {0}" -f $packageDir)
Write-Host ("  Zip     : {0}" -f $zipFile.FullName)
Write-Host ("  Size    : {0:N0} bytes ({1:N1} KiB)" -f $zipFile.Length, ($zipFile.Length / 1KB))
Write-Host ("  Entries : {0}" -f $actual.Count)
foreach ($name in ($actual | Sort-Object)) {
    Write-Host ("    {0}" -f $name)
}
exit 0
