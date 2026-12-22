@echo off
rem Handover AI — запуск установщика для Windows двойным щелчком.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1" %*
pause
