@echo off
rem Builds the browser build and starts it: vite preview in the background, plus the game
rem in its own Edge app window (separate profile, so your normal browser is never touched).
rem Stop everything with scripts\stop-web.cmd.
setlocal
cd /d "%~dp0.."

set "PORT=4173"
set "URL=http://localhost:%PORT%/"
set "RUN=%CD%\.run"
set "BROWSER_PROFILE=%RUN%\browser-profile"
set "EDGE=%ProgramFiles(x86)%\Microsoft\Edge\Application\msedge.exe"

rem cargo is on PATH after a new login; fall back to the rustup default location.
where cargo >nul 2>nul || if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

powershell -NoProfile -Command "if (Get-NetTCPConnection -LocalPort %PORT% -State Listen -ErrorAction SilentlyContinue) { exit 1 }"
if errorlevel 1 (
  echo start-web: port %PORT% is already in use. Run scripts\stop-web.cmd first.
  exit /b 1
)

echo start-web: building...
call npm run build:wasm || goto :failed
call npm run build -w client || goto :failed

if not exist "%RUN%" mkdir "%RUN%"

echo start-web: starting server on %URL%
powershell -NoProfile -Command ^
  "$p = Start-Process -FilePath node -ArgumentList '%CD%\node_modules\vite\bin\vite.js','preview','--port','%PORT%','--strictPort' -WorkingDirectory '%CD%\client' -WindowStyle Hidden -RedirectStandardOutput '%RUN%\server.log' -RedirectStandardError '%RUN%\server.err.log' -PassThru;" ^
  "Set-Content -Path '%RUN%\server.pid' -Value $p.Id;" ^
  "for ($i = 0; $i -lt 60; $i++) {" ^
  "  try { Invoke-WebRequest -Uri '%URL%' -UseBasicParsing -TimeoutSec 1 | Out-Null; exit 0 } catch { }" ^
  "  if ($p.HasExited) { exit 2 }" ^
  "  Start-Sleep -Milliseconds 500" ^
  "}; exit 3"
if errorlevel 1 (
  echo start-web: server did not come up. See .run\server.log and .run\server.err.log
  call "%~dp0stop-web.cmd" >nul
  exit /b 1
)

rem Start-Process (not cmd's `start`) so Edge doesn't inherit this script's output handles;
rem otherwise anything capturing our output would wait until the window is closed.
if exist "%EDGE%" (
  powershell -NoProfile -Command "Start-Process -FilePath '%EDGE%' -ArgumentList '--app=%URL%','--user-data-dir=%BROWSER_PROFILE%','--no-first-run','--no-default-browser-check'"
) else (
  echo start-web: Edge not found; open %URL% yourself.
)

echo start-web: running at %URL%  ^(stop with scripts\stop-web.cmd^)
exit /b 0

:failed
echo start-web: build failed.
exit /b 1
