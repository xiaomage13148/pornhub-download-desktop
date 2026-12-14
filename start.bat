@echo off
setlocal EnableExtensions DisableDelayedExpansion
title pornhub-download-desktop - Start
powershell.exe -NoLogo -NoProfile -ExecutionPolicy RemoteSigned -File "%~dp0scripts\release.ps1" -Launch
if errorlevel 1 (
    echo.
    echo Start failed. Please check the messages above.
    pause
    exit /b 1
)
exit /b 0
