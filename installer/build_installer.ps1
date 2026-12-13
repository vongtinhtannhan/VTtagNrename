$ErrorActionPreference = "Stop"

$AppDir = Split-Path -Parent $PSScriptRoot
Set-Location $AppDir

$Version = (Select-String -Path (Join-Path $AppDir "Cargo.toml") -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches.Groups[1].Value
if (-not $Version) { $Version = "1.0.0" }

Write-Host "==> Running tests..."
cargo test
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "==> Building release binary..."
cargo build --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$ReleaseExe = Join-Path $AppDir "target\release\tagrename.exe"
$DistDir = Join-Path $AppDir "dist"
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

$IsccCandidates = @(
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
)
$Iscc = $IsccCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $Iscc) {
    throw "ISCC.exe (Inno Setup 6) not found."
}

$IssPath = Join-Path $PSScriptRoot "vt_tag_rename.iss"
Write-Host "==> Compiling installer with $Iscc..."
& $Iscc $IssPath
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$PortableName = "VT_TagRename_Portable_$Version"
$PortableDir = Join-Path $DistDir $PortableName
$PortableZip = Join-Path $DistDir "$PortableName.zip"

Write-Host "==> Building portable package ($PortableName)..."
if (Test-Path $PortableDir) { Remove-Item -Recurse -Force $PortableDir }
if (Test-Path $PortableZip) { Remove-Item -Force $PortableZip }

$PortableDocsDir = Join-Path $PortableDir "docs"
New-Item -ItemType Directory -Force -Path $PortableDocsDir | Out-Null
Copy-Item $ReleaseExe (Join-Path $PortableDir "VT_TagRename.exe") -Force
Copy-Item (Join-Path $AppDir "docs\huong_dan.html") (Join-Path $PortableDocsDir "huong_dan.html") -Force

@(
    "VT Tag & Rename v$Version - Portable Mode"
    "Keep this file next to VT_TagRename.exe to store settings.json locally inside this folder."
) | Set-Content -Path (Join-Path $PortableDir "portable.txt") -Encoding UTF8

Compress-Archive -Path $PortableDir -DestinationPath $PortableZip -CompressionLevel Optimal -Force

Write-Host "==> Done! Output artifacts in $DistDir :"
Get-ChildItem $DistDir | Select-Object Name, Length, LastWriteTime | Format-Table -AutoSize
