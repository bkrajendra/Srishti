@echo off
rem Srishti launcher: creates a world on first run, then runs it and serves the observer.
rem Open http://127.0.0.1:8080/ once it says "observer API listening". Ctrl+C saves and stops.
setlocal
cd /d "%~dp0"
set "HAS_WORLD="
for /f "delims=" %%w in ('srishti-host.exe worlds 2^>nul') do set "HAS_WORLD=1"
if not defined HAS_WORLD (
    srishti-host.exe init --name Valley --seed 42 || goto :fail
)
start "" cmd /c "timeout /t 4 /nobreak >nul & start http://127.0.0.1:8080/"
srishti-host.exe run %*
goto :eof
:fail
echo Could not create a world. See the messages above.
pause
