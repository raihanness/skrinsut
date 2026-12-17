# Package a Windows build and the tracked server files for the current commit.
param([string]$Executable = 'dist\Skrinsut.exe', [switch]$CloudOnly, [switch]$DesktopOnly)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath "$PSScriptRoot\.."
try {
    if ($CloudOnly -and $DesktopOnly) { throw 'Choose one component or neither.' }
    $version = (Get-Content -LiteralPath cloud\package.json -Raw | ConvertFrom-Json).version
    if ($version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+(-[a-zA-Z0-9.-]+)?$') { throw 'Invalid package version' }
    $outputDir = if ($CloudOnly) { "release\cloud-v$version" } elseif ($DesktopOnly) { 'release\desktop' } else { 'release' }
    New-Item -ItemType Directory -Force -Path $outputDir | Out-Null
    $server = "Skrinsut-Cloud-v$version.tar.gz"
    $artifacts = @()
    if (!$CloudOnly) {
        # The desktop updater follows the latest desktop tag. Cloud releases
        # can move independently without relabeling an existing EXE.
        $manifest = Get-Content -LiteralPath Cargo.toml -Raw
        if ($manifest -notmatch '(?m)^version = "([0-9]+\.[0-9]+\.[0-9]+(?:-[a-zA-Z0-9.-]+)?)"') {
            throw 'Invalid desktop version'
        }
        $desktop = "Skrinsut-v$($Matches[1])-windows-x64.zip"
        # Stripped binaries may still contain absolute source paths in panic messages.
        $binary = [IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $Executable).Path)
        $strings = [Text.Encoding]::UTF8.GetString($binary).Replace([string][char]0, '')
        foreach ($prefix in @($PWD.Path, $env:USERPROFILE, $env:CARGO_HOME)) {
            if ($prefix -and $strings.IndexOf($prefix, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
                throw 'Local build path in desktop executable. Rebuild with build.ps1 before packaging.'
            }
        }
        Compress-Archive -LiteralPath $Executable, LICENSE, THIRD-PARTY-NOTICES.txt -DestinationPath "$outputDir\$desktop" -Force
        $artifacts += $desktop
    }
    if (!$DesktopOnly) {
        $artifacts += $server

        # Never include a local .env, the database, or server credentials.
        git archive --format=tar.gz --prefix=skrinsut/ --output="$outputDir/$server" HEAD -- `
            LICENSE "Start Cloud.cmd" docs/gallery.png docs/keys.png cloud/README.md cloud/Dockerfile cloud/.dockerignore `
            cloud/.env.example cloud/compose.yaml cloud/compose.https.yaml cloud/compose.tunnel.yaml `
            cloud/Caddyfile cloud/deploy-tunnel.sh cloud/package.json cloud/package-lock.json `
            cloud/server.mjs cloud/gallery.mjs cloud/keys.mjs cloud/test.mjs cloud/web
        if ($LASTEXITCODE) { throw 'Could not package the server' }
    }
    $sums = foreach ($name in $artifacts) {
        $hash = (Get-FileHash -LiteralPath "$outputDir\$name" -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $name"
    }
    $sums | Set-Content -LiteralPath "$outputDir\SHA256SUMS.txt" -Encoding ascii
    $sums
} finally {
    Pop-Location
}
