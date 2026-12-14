@echo off
setlocal EnableExtensions DisableDelayedExpansion
title pornhub-download-desktop - Package
powershell.exe -NoLogo -NoProfile -ExecutionPolicy RemoteSigned -File "%~dp0scripts\release.ps1" -Installer
if errorlevel 1 (
    echo.
    echo Package failed. Please check the messages above.
    pause
    exit /b 1
)
echo.
echo Package ready in the release folder.
pause
exit /b 0
