@echo off
rem Handover AI - Windows installer launcher (double-click).
rem Keep this file ASCII-only: cmd.exe uses the OEM code page.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1" %*
pause
