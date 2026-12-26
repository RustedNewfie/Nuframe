param(
  [string]$Version = "",
  [switch]$RequireInstaller
)
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

if (-not $Version) {
  $line = Select-String -Path "Cargo.toml" -Pattern '^version = "([^"]+)"' | Select-Object -First 1
  if (-not $line -or -not $line.Matches.Count) {
    throw "Could not parse version from Cargo.toml"
  }
  $Version = $line.Matches[0].Groups[1].Value
}

if ($RequireInstaller) {
  $env:NUFRAME_REQUIRE_RESOURCES = "1"
}
Write-Host "Building Nuframe v$Version (Windows x64)..."
cargo build --locked --release
if ($LASTEXITCODE -ne 0) {
  throw "cargo build failed with exit code $LASTEXITCODE"
}

New-Item -ItemType Directory -Force -Path "dist" | Out-Null
$stage = "target\win-portable"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force -Path $stage | Out-Null
Copy-Item "target\release\nuframe-comic-optimizer.exe" "$stage\nuframe-comic-optimizer.exe"
Copy-Item "LICENSE" "$stage\LICENSE.txt"
Copy-Item "README.md" "$stage\README.md"

$zipPath = "dist\Nuframe-$Version-windows-x64-portable.zip"
if (Test-Path $zipPath) { Remove-Item -Force $zipPath }
Compress-Archive -Path "$stage\*" -DestinationPath $zipPath
Write-Host "Created $zipPath"

$isccCmd = Get-Command "ISCC.exe" -ErrorAction SilentlyContinue
if (-not $isccCmd) { $isccCmd = Get-Command "iscc" -ErrorAction SilentlyContinue }
$isccPath = if ($isccCmd) {
  $isccCmd.Source
} elseif (Test-Path "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe") {
  "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
} elseif (Test-Path "${env:ProgramFiles}\Inno Setup 6\ISCC.exe") {
  "${env:ProgramFiles}\Inno Setup 6\ISCC.exe"
} else {
  $null
}

if ($isccPath) {
  & $isccPath "/DAppVersion=$Version" "installer\windows\nuframe.iss"
  if ($LASTEXITCODE -ne 0) {
    throw "Inno Setup (ISCC.exe) failed with exit code $LASTEXITCODE"
  }
} elseif ($RequireInstaller) {
  throw "Inno Setup (ISCC.exe) not found in PATH or default Program Files locations."
} else {
  Write-Host "Inno Setup (ISCC.exe) not found; skipping setup .exe build."
}
