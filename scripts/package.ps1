# Package a Windows build and the tracked server files for the current commit.
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath "$PSScriptRoot\.."
try {
    $version = (Get-Content -LiteralPath cloud\package.json -Raw | ConvertFrom-Json).version
    if ($version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+(-[a-zA-Z0-9.-]+)?$') { throw 'Invalid package version' }
    if (!(Select-String -LiteralPath Cargo.toml -SimpleMatch "version = ""$version""")) { throw 'Version mismatch' }
    New-Item -ItemType Directory -Force -Path release | Out-Null
    $desktop = "Skrinsut-v$version-windows-x64.zip"
    $server = "Skrinsut-Cloud-v$version.tar.gz"
    Compress-Archive -LiteralPath dist\Skrinsut.exe, LICENSE, THIRD-PARTY-NOTICES.txt -DestinationPath "release\$desktop" -Force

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
