@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0cloud" || exit /b 1
where.exe node.exe >nul 2>nul
if errorlevel 1 (
    for /d %%G in ("%APPDATA%\fnm\node-versions\v*") do if exist "%%G\installation\node.exe" set "PATH=%%G\installation;%PATH%"
)
node -e "process.exit(parseInt(process.versions.node) >= 24 ? 0 : 1)" 2>nul
if errorlevel 1 (
    echo Install Node.js 24 or later, then run Start Cloud again.
    pause
    exit /b 1
)
if not exist "node_modules\sharp\package.json" (
    call npm.cmd ci --omit=dev --no-fund --no-audit
    if errorlevel 1 (
        pause
        exit /b 1
    )
)
node server.mjs --local
if errorlevel 1 pause
