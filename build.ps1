[CmdletBinding()]
param([switch]$Check,[switch]$Smoke)
$ErrorActionPreference = 'Stop'
$oldPath, $oldCargo, $oldRust = $env:Path, $env:CARGO_HOME, $env:RUSTUP_HOME
Push-Location -LiteralPath $PSScriptRoot
try {
    # Use the workspace toolchain if available, or the developer's usual Rust installation.
    if (Test-Path -LiteralPath '.toolchain\cargo\bin\cargo.exe') {
        $env:CARGO_HOME = "$PSScriptRoot\.toolchain\cargo"
        $env:RUSTUP_HOME = "$PSScriptRoot\.toolchain\rustup"
        $env:Path = "$PSScriptRoot\.toolchain\mingw64\bin;$env:CARGO_HOME\bin;$env:Path"
    }
    if ($Check) {
        cargo fmt --check
        if ($LASTEXITCODE) {throw 'Format check failed'}
        cargo clippy --locked --all-targets -- -D warnings
        if ($LASTEXITCODE) {throw 'Clippy failed'}
        cargo test --locked
        if ($LASTEXITCODE) {throw 'Tests failed'}
    }
    cargo build --locked --release
    if ($LASTEXITCODE) {throw 'Release build failed'}
    New-Item -ItemType Directory -Force -Path dist | Out-Null
    Copy-Item -LiteralPath target\release\skrinsut.exe -Destination dist\Skrinsut.exe -Force
    if ($Smoke) {
        & "$PSScriptRoot\scripts\smoke.ps1" -Executable "$PSScriptRoot\dist\Skrinsut.exe"
    }
    Get-Item -LiteralPath dist\Skrinsut.exe | Select-Object FullName, Length
} finally {
    Pop-Location
    $env:Path, $env:CARGO_HOME, $env:RUSTUP_HOME = $oldPath, $oldCargo, $oldRust
}
