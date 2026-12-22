@echo off
setlocal DisableDelayedExpansion
if not exist "%~dp0BuildLocal.exe" (
    echo Extract the whole release ZIP first. For a source checkout see README.md.
    pause
    exit /b 1
)
if "%~1"=="" (
    "%~dp0BuildLocal.exe"
) else (
    "%~dp0BuildLocal.exe" "%~1"
)
exit /b %errorlevel%
