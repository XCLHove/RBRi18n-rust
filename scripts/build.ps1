#requires -Version 5.1
<#
.SYNOPSIS
    Builds the RBRi18n-rust plugin for the 32-bit Richard Burns Rally process.

.DESCRIPTION
    Builds the i686 release/debug DLL with cargo.  The project pins the target in
    .cargo/config.toml, but this script passes --target explicitly so it also
    works when that file is not picked up.

    Cargo's library target is named RBRi18n_rust (Cargo forbids hyphens in
    library target names), so the raw build artifact is
    target\i686-pc-windows-msvc\<profile>\RBRi18n_rust.dll.  This script stages
    it under the product name:

        Release\RBRi18n-rust.dll

    (Debug builds also stage to that same path; package.ps1 uses Release only.)

.PARAMETER Configuration
    Release (default) or Debug.

.EXAMPLE
    pwsh -File scripts\build.ps1
    pwsh -File scripts\build.ps1 -Configuration Debug
#>
[CmdletBinding()]
param(
    [ValidateSet('Release', 'Debug')]
    [string]$Configuration = 'Release'
)

$ErrorActionPreference = 'Stop'

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$Target = 'i686-pc-windows-msvc'
$ProductName = 'RBRi18n-rust'
$CargoArtifactName = 'RBRi18n_rust'
$CargoToml = Join-Path $ProjectRoot 'Cargo.toml'

function Write-Step([string]$Message) {
    Write-Host "==> $Message" -ForegroundColor Cyan
}

function Fail([string]$Message) {
    Write-Host "ERROR: $Message" -ForegroundColor Red
    exit 1
}

# --- Preconditions -----------------------------------------------------------

if ($env:OS -ne 'Windows_NT') {
    Fail 'RBRi18n-rust is a Windows-only DLL (RBR is a 32-bit Windows game). Run this script on Windows.'
}

if (-not (Test-Path -LiteralPath $CargoToml -PathType Leaf)) {
    Fail "Cargo.toml not found at $CargoToml. Is scripts\build.ps1 still inside the RBRi18n-rust project?"
}

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Fail 'cargo was not found on PATH. Install Rust from https://rustup.rs and open a new terminal.'
}

# --- Ensure the 32-bit MSVC target is installed ------------------------------

$rustup = Get-Command rustup -ErrorAction SilentlyContinue
if ($rustup) {
    $installed = @(& rustup target list --installed 2>$null)
    if ($LASTEXITCODE -ne 0) {
        Fail "rustup target list failed (exit code $LASTEXITCODE). Check your Rust toolchain installation."
    }

    $hasTarget = @($installed | Where-Object { $_.Trim() -eq $Target }).Count -gt 0
    if (-not $hasTarget) {
        Write-Step "Rust target $Target is not installed; adding it with rustup..."
        & rustup target add $Target
        if ($LASTEXITCODE -ne 0) {
            Fail "Could not install the Rust target '$Target'. Run 'rustup target add $Target' manually and check your network/proxy."
        }

        $installed = @(& rustup target list --installed 2>$null)
        $hasTarget = @($installed | Where-Object { $_.Trim() -eq $Target }).Count -gt 0
        if (-not $hasTarget) {
            Fail "rustup reported success but '$Target' is still not installed. Run 'rustup target add $Target' manually."
        }
    }
}
else {
    Write-Warning "rustup was not found on PATH; assuming the '$Target' target is already installed. If cargo fails with 'target may not be installed', install rustup and run 'rustup target add $Target'."
}

Push-Location -LiteralPath $ProjectRoot
try {
    # --- Build ----------------------------------------------------------------

    $cargoArgs = @('build', '--target', $Target)
    if ($Configuration -eq 'Release') {
        $cargoArgs += '--release'
    }

    Write-Step ("Building {0}: cargo {1}" -f $Configuration, ($cargoArgs -join ' '))
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) {
        Fail "cargo build failed (exit code $LASTEXITCODE)."
    }
}
finally {
    Pop-Location
}

# --- Validate the artifact ----------------------------------------------------

$profileDir = if ($Configuration -eq 'Release') { 'release' } else { 'debug' }
$builtDll = Join-Path $ProjectRoot ("target\{0}\{1}\{2}.dll" -f $Target, $profileDir, $CargoArtifactName)
$releaseDir = Join-Path $ProjectRoot 'Release'
$dllPath = Join-Path $releaseDir ("{0}.dll" -f $ProductName)

if (-not (Test-Path -LiteralPath $builtDll -PathType Leaf)) {
    Fail "Build reported success but the expected cargo DLL was not produced: $builtDll"
}

if (-not (Test-Path -LiteralPath $releaseDir -PathType Container)) {
    New-Item -ItemType Directory -Path $releaseDir -Force | Out-Null
}
Copy-Item -LiteralPath $builtDll -Destination $dllPath -Force

$dll = Get-Item -LiteralPath $dllPath
$built = Get-Item -LiteralPath $builtDll
if ($dll.Length -le 0 -or $dll.Length -ne $built.Length) {
    Fail "The staged DLL is empty or does not match the cargo artifact: $dllPath ($($dll.Length) vs $($built.Length))"
}

# Sanity check: the DLL must be a 32-bit x86 PE image (machine 0x014C), because
# RBR runs as a 32-bit process and cannot load an x64 DLL.
try {
    $bytes = [System.IO.File]::ReadAllBytes($dllPath)
    if ($bytes.Length -lt 0x40) { throw 'file is too small to be a PE image' }
    $peOffset = [BitConverter]::ToInt32($bytes, 0x3C)
    if ($peOffset -lt 0 -or ($peOffset + 6) -gt $bytes.Length) { throw 'invalid PE header offset' }
    $machine = [BitConverter]::ToUInt16($bytes, $peOffset + 4)
    if ($machine -ne 0x014C) {
        Fail ("The produced DLL is not a 32-bit x86 PE image (machine=0x{0:X4}). RBR requires i686-pc-windows-msvc." -f $machine)
    }
}
catch {
    Fail ("Could not verify the PE header of {0}: {1}" -f $dllPath, $_.Exception.Message)
}

# The RBR launcher displays the plugin version from the DLL's PE version
# resource. build.rs embeds FileVersion/ProductVersion from Cargo.toml, so make
# sure the staged artifact really carries them (and that the two versions did
# not drift apart). Fail here instead of silently publishing a blank version.
$packageVersion = $null
$inPackageSection = $false
foreach ($line in Get-Content -LiteralPath $CargoToml) {
    if ($line -match '^\s*\[([^\]]+)\]\s*$') {
        $inPackageSection = ($Matches[1] -eq 'package')
        continue
    }
    if ($inPackageSection -and $line -match '^\s*version\s*=\s*"([^"]+)"\s*$') {
        $packageVersion = $Matches[1]
        break
    }
}
if (-not $packageVersion -or $packageVersion -notmatch '^\d+\.\d+\.\d+$') {
    Fail ("Could not read a MAJOR.MINOR.PATCH version from {0}" -f $CargoToml)
}
$expectedFileVersion = "{0}.0" -f $packageVersion
$versionInfo = [System.Diagnostics.FileVersionInfo]::GetVersionInfo($dllPath)
if ($versionInfo.FileVersion -ne $expectedFileVersion -or
    $versionInfo.ProductVersion -ne $expectedFileVersion) {
    Fail ("The DLL version resource does not match Cargo.toml. Expected FileVersion/ProductVersion '{0}', got FileVersion '{1}' and ProductVersion '{2}'." -f $expectedFileVersion, $versionInfo.FileVersion, $versionInfo.ProductVersion)
}

Write-Host ''
Write-Host 'Build succeeded.' -ForegroundColor Green
Write-Host ("  Configuration : {0}" -f $Configuration)
Write-Host ("  Cargo DLL     : {0}" -f $built.FullName)
Write-Host ("  Product DLL   : {0}" -f $dll.FullName)
Write-Host ("  Size          : {0:N0} bytes ({1:N1} KiB)" -f $dll.Length, ($dll.Length / 1KB))
Write-Host ("  Architecture  : i386 (PE machine 0x014C)")
Write-Host ("  FileVersion   : {0}" -f $versionInfo.FileVersion)
Write-Host ("  ProductVersion: {0}" -f $versionInfo.ProductVersion)
exit 0
