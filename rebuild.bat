@echo off
setlocal EnableExtensions DisableDelayedExpansion
title pornhub-download-desktop - Rebuild
powershell.exe -NoLogo -NoProfile -ExecutionPolicy RemoteSigned -File "%~dp0scripts\release.ps1" -Rebuild -Launch
if errorlevel 1 (
    echo.
    echo Rebuild failed. Please check the messages above.
    pause
    exit /b 1
)
exit /b 0
