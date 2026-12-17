[CmdletBinding()]
param([switch]$Check,[switch]$Smoke,[string]$OutputDirectory = 'dist')
$ErrorActionPreference = 'Stop'
$oldPath, $oldCargo, $oldRust = $env:Path, $env:CARGO_HOME, $env:RUSTUP_HOME
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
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
    # Dependency panic messages can contain absolute paths even after stripping.
    # Encoded flags keep Windows paths containing spaces in one argument.
    $flags = @()
    if ($oldFlags) { $flags += $oldFlags }
    elseif ($env:RUSTFLAGS) { $flags += $env:RUSTFLAGS -split '\s+' }
    if ($env:USERPROFILE) { $flags += "--remap-path-prefix=$env:USERPROFILE=/user" }
    $flags += "--remap-path-prefix=$PWD=/skrinsut"
    if ($env:CARGO_HOME) { $flags += "--remap-path-prefix=$env:CARGO_HOME=/cargo" }
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    cargo build --locked --release
    if ($LASTEXITCODE) {throw 'Release build failed'}
    New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
    $exe = Join-Path $OutputDirectory 'Skrinsut.exe'
    Copy-Item -LiteralPath target\release\skrinsut.exe -Destination $exe -Force
    if ($Smoke) {
        & "$PSScriptRoot\scripts\smoke.ps1" -Executable (Resolve-Path -LiteralPath $exe).Path
    }
    Get-Item -LiteralPath $exe | Select-Object FullName, Length
} finally {
    Pop-Location
    $env:Path, $env:CARGO_HOME, $env:RUSTUP_HOME = $oldPath, $oldCargo, $oldRust
    $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
}
