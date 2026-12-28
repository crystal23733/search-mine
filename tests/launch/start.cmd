@echo off
setlocal
pushd "%~dp0" || exit /b 1
where py >nul 2>nul
if errorlevel 1 (
  python launch.py %*
) else (
  py -3 launch.py %*
)
set "result=%ERRORLEVEL%"
popd
if "%~1"=="" pause
exit /b %result%
