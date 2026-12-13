#!/usr/bin/env pwsh
<#
.SYNOPSIS
    Builds a self-contained portable Windows bundle for Amuseic containing
    AMuseic.exe, amuseic-auth-helper.exe, Qt 6 runtime DLLs/QML modules
    (via windeployqt), and optional ONNX Runtime / DirectML DLLs, plus a zip archive.
#>

param(
    [ValidateSet("release", "debug")]
    [string]$Profile = "release",
    [switch]$NoZip
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $RootDir

$BundleDir = Join-Path $RootDir "target\AMuseic-windows"
$ZipPath   = Join-Path $RootDir "target\AMuseic-windows.zip"

Write-Host "==> Building amuseic-app and amuseic-auth-helper ($Profile)..." -ForegroundColor Cyan
$cargoArgs = @("build")
if ($Profile -eq "release") {
    $cargoArgs += "--release"
}
$cargoArgs += @("-p", "amuseic-app", "-p", "amuseic-auth-helper")
& cargo @cargoArgs
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$BinDir    = Join-Path $RootDir "target\$Profile"
$AppBin    = Join-Path $BinDir "AMuseic.exe"
$HelperBin = Join-Path $BinDir "amuseic-auth-helper.exe"

if (-not (Test-Path -LiteralPath $AppBin -PathType Leaf)) {
    throw "Expected main binary at $AppBin"
}
if (-not (Test-Path -LiteralPath $HelperBin -PathType Leaf)) {
    throw "Expected auth helper binary at $HelperBin"
}

Write-Host "==> Assembling $BundleDir..." -ForegroundColor Cyan
if (Test-Path -LiteralPath $BundleDir) {
    Remove-Item -LiteralPath $BundleDir -Recurse -Force
}
New-Item -ItemType Directory -Path $BundleDir -Force | Out-Null

Copy-Item -LiteralPath $AppBin    -Destination (Join-Path $BundleDir "AMuseic.exe")
Copy-Item -LiteralPath $HelperBin -Destination (Join-Path $BundleDir "amuseic-auth-helper.exe")

# Copy any ONNX Runtime / DirectML / companion DLLs emitted next to the binaries
foreach ($searchDir in @($BinDir, (Join-Path $BinDir "deps"))) {
    if (-not (Test-Path -LiteralPath $searchDir -PathType Container)) { continue }
    foreach ($pattern in @("onnxruntime*.dll", "DirectML.dll", "WebView2Loader.dll")) {
        Get-ChildItem -Path $searchDir -Filter $pattern -File -ErrorAction SilentlyContinue | ForEach-Object {
            Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $BundleDir $_.Name) -Force
        }
    }
}

# Locate windeployqt from QMAKE or PATH
$WindeployQt = $null
if (-not [string]::IsNullOrWhiteSpace($env:QMAKE) -and (Test-Path -LiteralPath $env:QMAKE -PathType Leaf)) {
    $qtBins = (& $env:QMAKE -query QT_HOST_BINS 2>$null | Out-String).Trim()
    if (-not [string]::IsNullOrWhiteSpace($qtBins)) {
        $cand = Join-Path $qtBins "windeployqt.exe"
        if (Test-Path -LiteralPath $cand -PathType Leaf) { $WindeployQt = $cand }
    }
    if (-not $WindeployQt) {
        $cand = Join-Path (Split-Path -Parent $env:QMAKE) "windeployqt.exe"
        if (Test-Path -LiteralPath $cand -PathType Leaf) { $WindeployQt = $cand }
    }
}
if (-not $WindeployQt) {
    $cmd = Get-Command windeployqt.exe -ErrorAction SilentlyContinue
    if ($cmd) { $WindeployQt = $cmd.Source }
}

if ($WindeployQt) {
    Write-Host "==> Deploying Qt 6 runtime with $WindeployQt..." -ForegroundColor Cyan
    $deployArgs = @(
        "--qmldir", (Join-Path $RootDir "crates\amuseic-app\qml"),
        "--qmldir", (Join-Path $RootDir "crates\amuseic-lyrics\qml"),
        "--no-compiler-runtime",
        "--no-translations",
        "--no-opengl-sw",
        "--no-system-d3d-compiler"
    )
    if ($Profile -eq "release") {
        $deployArgs += "--release"
    } else {
        $deployArgs += "--debug"
    }
    $deployArgs += (Join-Path $BundleDir "AMuseic.exe")
    & $WindeployQt @deployArgs
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    foreach ($dirName in @("sqldrivers", "position", "sensors", "qmltooling", "generic", "networkinformation", "translations")) {
        $p = Join-Path $BundleDir $dirName
        if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p -Recurse -Force }
    }

    $imgDir = Join-Path $BundleDir "imageformats"
    if (Test-Path -LiteralPath $imgDir -PathType Container) {
        $keepImg = @("qjpeg.dll", "qsvg.dll", "qwebp.dll", "qgif.dll", "qico.dll")
        Get-ChildItem -LiteralPath $imgDir -File | Where-Object { $keepImg -notcontains $_.Name.ToLowerInvariant() } | Remove-Item -Force
    }

    $controlsDir = Join-Path $BundleDir "qml\QtQuick\Controls"
    if (Test-Path -LiteralPath $controlsDir -PathType Container) {
        foreach ($style in @("FluentWinUI3", "Fusion", "Imagine", "Material", "Universal", "Windows", "macOS", "iOS")) {
            foreach ($sub in @($style, "${style}Impl")) {
                $sp = Join-Path $controlsDir $sub
                if (Test-Path -LiteralPath $sp) { Remove-Item -LiteralPath $sp -Recurse -Force }
            }
        }
    }

    $qmlRoot = Join-Path $BundleDir "qml"
    if (Test-Path -LiteralPath $qmlRoot -PathType Container) {
        # Ensure every deployed QML module directory retains its qmldir manifest
        $qtQmlDir = $null
        if (-not [string]::IsNullOrWhiteSpace($env:QMAKE) -and (Test-Path -LiteralPath $env:QMAKE -PathType Leaf)) {
            $qtQmlDir = (& $env:QMAKE -query QT_INSTALL_QML 2>$null | Out-String).Trim()
        }
        if ([string]::IsNullOrWhiteSpace($qtQmlDir) -or -not (Test-Path -LiteralPath $qtQmlDir -PathType Container)) {
            $qtQmlDir = Join-Path (Split-Path -Parent (Split-Path -Parent $WindeployQt)) "qml"
        }
        if (Test-Path -LiteralPath $qtQmlDir -PathType Container) {
            Get-ChildItem -LiteralPath $qmlRoot -Recurse -Directory -ErrorAction SilentlyContinue | ForEach-Object {
                $rel = $_.FullName.Substring($qmlRoot.Length).TrimStart('\', '/')
                $srcQmldir = Join-Path (Join-Path $qtQmlDir $rel) "qmldir"
                $dstQmldir = Join-Path $_.FullName "qmldir"
                if ((Test-Path -LiteralPath $srcQmldir -PathType Leaf) -and -not (Test-Path -LiteralPath $dstQmldir -PathType Leaf)) {
                    Copy-Item -LiteralPath $srcQmldir -Destination $dstQmldir -Force
                }
            }
        }

        Get-ChildItem -LiteralPath $qmlRoot -Recurse -Directory -Filter "designer" -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force
        Get-ChildItem -LiteralPath $qmlRoot -Recurse -File -Include "*.qmltypes", "*.pdb" -ErrorAction SilentlyContinue | Remove-Item -Force
    }

    # Point Qt 6 at the bundled ./qml and plugin directories on machines without Qt installed.
    $qtConfContent = "[Paths]`r`nPrefix = .`r`nPlugins = .`r`nQmlImports = qml`r`nQml2Imports = qml`r`n"
    [System.IO.File]::WriteAllText((Join-Path $BundleDir "qt.conf"), $qtConfContent, [System.Text.UTF8Encoding]::new($false))

    foreach ($dllPat in @(
        "Qt6QuickControls2FluentWinUI3*.dll",
        "Qt6QuickControls2Fusion*.dll",
        "Qt6QuickControls2Imagine*.dll",
        "Qt6QuickControls2Material*.dll",
        "Qt6QuickControls2Universal*.dll",
        "Qt6QuickControls2Windows*.dll",
        "Qt6Sql*.dll",
        "Qt6VirtualKeyboard*.dll",
        "Qt6Pdf*.dll",
        "opengl32sw.dll",
        "d3dcompiler_*.dll"
    )) {
        Get-ChildItem -Path $BundleDir -Filter $dllPat -File -ErrorAction SilentlyContinue | Remove-Item -Force
    }
} else {
    Write-Warning "windeployqt.exe not found; Qt 6 DLLs were not bundled. Set QMAKE or add Qt bin/ to PATH."
}

if (-not $NoZip) {
    Write-Host "==> Creating portable archive $ZipPath..." -ForegroundColor Cyan
    if (Test-Path -LiteralPath $ZipPath) {
        Remove-Item -LiteralPath $ZipPath -Force
    }
    $sevenZip = Get-Command 7z.exe -ErrorAction SilentlyContinue
    if ($sevenZip) {
        & $sevenZip.Source a -tzip -mx=9 $ZipPath (Join-Path $BundleDir "*") | Out-Null
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    } else {
        Compress-Archive -Path (Join-Path $BundleDir "*") -DestinationPath $ZipPath -CompressionLevel Optimal
    }
    Write-Host "==> Done! Launch: $BundleDir\AMuseic.exe (archive: $ZipPath)" -ForegroundColor Green
} else {
    Write-Host "==> Done! Launch: $BundleDir\AMuseic.exe" -ForegroundColor Green
}
