@echo off
cd /d "%~dp0"
set PYTHONUTF8=1
if exist "runtime\python.exe" (
  "runtime\python.exe" desktop_host.py %*
) else (
  py -3 desktop_host.py %*
)
