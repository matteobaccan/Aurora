# Copyright (c) 2026 Matteo Baccan
# https://github.com/matteobaccan/Aurora
# SPDX-License-Identifier: MIT
<#
.SYNOPSIS
    Aurora-RS release packaging script for Windows (x64 / arm64).
.DESCRIPTION
    Automatically detects Visual Studio 2022 MSVC and Windows SDK (`link.exe`, `rc.exe`),
    runs the workspace test suite, builds a release `aurora.exe` with embedded icon and
    VERSIONINFO metadata, packages a ZIP archive into `dist/`, and computes SHA256SUMS.txt.
.EXAMPLE
    .\scripts\release-windows.ps1
    .\scripts\release-windows.ps1 -Version "0.1.0" -Target "x86_64-pc-windows-msvc"
#>
param(
    [string]$Version = "",
    [string]$Target = "x86_64-pc-windows-msvc",
    [switch]$SkipTests
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Set-Location $RepoRoot

if ([string]::IsNullOrWhiteSpace($Version)) {
    $toml = Get-Content (Join-Path $RepoRoot "Cargo.toml") -Raw
    if ($toml -match 'version\s*=\s*"([^"]+)"') {
        $Version = $Matches[1]
    } else {
        $Version = "0.1.0"
    }
}

# Detect MSVC and Windows SDK to avoid collisions with GNU coreutils `link.exe`
$vsRoots = @(
    "C:\Program Files\Microsoft Visual Studio\2022\Enterprise\VC\Tools\MSVC",
    "C:\Program Files\Microsoft Visual Studio\2022\Professional\VC\Tools\MSVC",
    "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Tools\MSVC",
    "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC"
)
$msvcDir = $null
foreach ($r in $vsRoots) {
    if (Test-Path $r) {
        $latest = Get-ChildItem $r -Directory | Sort-Object Name -Descending | Select-Object -First 1
        if ($latest) { $msvcDir = $latest.FullName; break }
    }
}
$sdkLibBase = "C:\Program Files (x86)\Windows Kits\10\Lib"
$sdkBinBase = "C:\Program Files (x86)\Windows Kits\10\bin"
$archFolder = if ($Target -like "aarch64*") { "arm64" } else { "x64" }

if ($msvcDir -and (Test-Path $sdkLibBase)) {
    $sdkLib = (Get-ChildItem $sdkLibBase -Directory | Sort-Object Name -Descending | Select-Object -First 1).FullName
    $sdkBin = (Get-ChildItem $sdkBinBase -Directory | Sort-Object Name -Descending | Select-Object -First 1).FullName
    $env:PATH = "$msvcDir\bin\Hostx64\$archFolder;$sdkBin\x64;" + $env:PATH
    $env:LIB = "$msvcDir\lib\$archFolder;$sdkLib\um\$archFolder;$sdkLib\ucrt\$archFolder"
    $env:RC_EXE = "$sdkBin\x64\rc.exe"
    Write-Host "Configured MSVC toolchain: $msvcDir ($archFolder)" -ForegroundColor Cyan
}

if (-not $SkipTests) {
    Write-Host "Running workspace test suite..." -ForegroundColor Cyan
    cargo test --workspace
    if ($LASTEXITCODE -ne 0) { throw "Test suite failed!" }
}

Write-Host "Building release binary for $Target..." -ForegroundColor Cyan
cargo build --release --target $Target -p aurora-cli
if ($LASTEXITCODE -ne 0) { throw "Release build failed!" }

$ExePath = Join-Path $RepoRoot "target\$Target\release\aurora.exe"
if (-not (Test-Path $ExePath)) {
    $ExePath = Join-Path $RepoRoot "target\release\aurora.exe"
} else {
    # Keep default `target\release\aurora.exe` in sync so direct launches never hit a stale binary
    $DefaultRelDir = Join-Path $RepoRoot "target\release"
    New-Item -ItemType Directory -Force -Path $DefaultRelDir | Out-Null
    Copy-Item $ExePath (Join-Path $DefaultRelDir "aurora.exe") -Force
}

$ArchLabel = if ($Target -like "aarch64*") { "arm64" } else { "x64" }
$PkgName = "aurora-rs-v$Version-windows-$ArchLabel"
$DistDir = Join-Path $RepoRoot "dist"
$StageDir = Join-Path $DistDir $PkgName
New-Item -ItemType Directory -Force -Path $StageDir | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $StageDir "docs") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $StageDir "assets") | Out-Null

Copy-Item $ExePath (Join-Path $StageDir "aurora.exe") -Force
Copy-Item (Join-Path $RepoRoot "README.md") $StageDir -Force
Copy-Item (Join-Path $RepoRoot "LICENSE") $StageDir -Force
Copy-Item (Join-Path $RepoRoot "CHANGELOG.md") $StageDir -Force
Copy-Item (Join-Path $RepoRoot "docs\USER-GUIDE.md") (Join-Path $StageDir "docs\") -Force
if (Test-Path (Join-Path $RepoRoot "assets\aurora.ico")) {
    Copy-Item (Join-Path $RepoRoot "assets\aurora.ico") (Join-Path $StageDir "assets\") -Force
}

$ZipPath = Join-Path $DistDir "$PkgName.zip"
if (Test-Path $ZipPath) { Remove-Item $ZipPath -Force }
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory(
    $StageDir,
    $ZipPath,
    [System.IO.Compression.CompressionLevel]::Optimal,
    $true
)
Remove-Item $StageDir -Recurse -Force

$Hash = (Get-FileHash -Algorithm SHA256 $ZipPath).Hash.ToLower()
$SumLine = "$Hash  $PkgName.zip"
$SumFile = Join-Path $DistDir "SHA256SUMS.txt"
Set-Content -Path $SumFile -Value $SumLine -Encoding Ascii

Write-Host ""
Write-Host "Windows release package ready:" -ForegroundColor Green
Write-Host "  Archive : $ZipPath"
Write-Host "  SHA256  : $Hash"
