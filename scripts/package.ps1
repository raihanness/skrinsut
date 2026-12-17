# Package a Windows build and the tracked server files for the current commit.
param([string]$Executable = 'dist\Skrinsut.exe')
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath "$PSScriptRoot\.."
try {
    $version = (Get-Content -LiteralPath cloud\package.json -Raw | ConvertFrom-Json).version
    if ($version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+(-[a-zA-Z0-9.-]+)?$') { throw 'Invalid package version' }
    if (!(Select-String -LiteralPath Cargo.toml -SimpleMatch "version = ""$version""")) { throw 'Version mismatch' }
    New-Item -ItemType Directory -Force -Path release | Out-Null
    $desktop = "Skrinsut-v$version-windows-x64.zip"
    $server = "Skrinsut-Cloud-v$version.tar.gz"
    # Stripped binaries may still contain absolute source paths in panic messages.
    $binary = [IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $Executable).Path)
    $strings = [Text.Encoding]::UTF8.GetString($binary).Replace([string][char]0, '')
    foreach ($prefix in @($PWD.Path, $env:USERPROFILE, $env:CARGO_HOME)) {
        if ($prefix -and $strings.IndexOf($prefix, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
            throw 'Local build path in desktop executable. Rebuild with build.ps1 before packaging.'
        }
    }
    Compress-Archive -LiteralPath $Executable, LICENSE, THIRD-PARTY-NOTICES.txt -DestinationPath "release\$desktop" -Force

    # Never include a local .env, the database, or server credentials.
    git archive --format=tar.gz --prefix=skrinsut/ --output="release/$server" HEAD -- `
        LICENSE "Start Cloud.cmd" docs/gallery.png docs/keys.png cloud/README.md cloud/Dockerfile cloud/.dockerignore `
        cloud/.env.example cloud/compose.yaml cloud/compose.https.yaml cloud/compose.tunnel.yaml `
        cloud/Caddyfile cloud/deploy-tunnel.sh cloud/package.json cloud/package-lock.json `
        cloud/server.mjs cloud/keys.mjs cloud/test.mjs cloud/web
    if ($LASTEXITCODE) { throw 'Could not package the server' }
    $sums = foreach ($name in @($desktop, $server)) {
        $hash = (Get-FileHash -LiteralPath "release\$name" -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $name"
    }
    $sums | Set-Content -LiteralPath release\SHA256SUMS.txt -Encoding ascii
    $sums
} finally {
    Pop-Location
}
