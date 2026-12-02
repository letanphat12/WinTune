# Build standalone Windows executable for WinTune Studio (Rust + Tauri v2)
param(
    [switch]$SkipTests
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent $PSScriptRoot
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:LOCALAPPDATA\Programs\mingw64\bin;$env:LOCALAPPDATA\Programs\nodejs;" + $env:PATH

Write-Host "==> [1/4] Checking TypeScript & building frontend..." -ForegroundColor Cyan
Set-Location $ProjectRoot
npx.cmd tsc --noEmit
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
npm.cmd run build
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

if (-not $SkipTests) {
    Write-Host "==> [2/4] Running Rust test suite..." -ForegroundColor Cyan
    Set-Location "$ProjectRoot\src-tauri"
    cargo test --no-fail-fast
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

Write-Host "==> [3/4] Building Tauri release binary..." -ForegroundColor Cyan
Set-Location "$ProjectRoot\src-tauri"
cargo build --release --bin wintune-studio --features custom-protocol
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "==> [4/4] Packaging release\WinTuneStudio.exe..." -ForegroundColor Cyan
$OutDir = Join-Path $ProjectRoot "release"
if (-not (Test-Path $OutDir)) { New-Item -ItemType Directory -Path $OutDir | Out-Null }
$ExeOut = Join-Path $OutDir "WinTuneStudio.exe"
Copy-Item "target\release\wintune-studio.exe" $ExeOut -Force

Get-Item $ExeOut | Select-Object FullName, Length, @{Name="SizeMB";Expression={[math]::Round($_.Length / 1MB, 2)}}
