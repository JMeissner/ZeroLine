@echo off
rem Starts the map editor: the Vite dev server in the background (not the preview server, so
rem a save also runs `harness map build` and Test play sees the change), plus the editor in
rem its own Edge app window (separate profile, so your normal browser is never touched).
rem Port 5174 keeps it clear of `npm run dev` (5173) and scripts\start-web.cmd (4173).
rem Stop everything with scripts\stop-editor.cmd.
setlocal
cd /d "%~dp0.."

set "PORT=5174"
set "URL=http://localhost:%PORT%/editor.html"
set "RUN=%CD%\.run"
set "BROWSER_PROFILE=%RUN%\editor-profile"
set "EDGE=%ProgramFiles(x86)%\Microsoft\Edge\Application\msedge.exe"

rem cargo is on PATH after a new login; fall back to the rustup default location. The server
rem inherits this PATH, and needs cargo for the builds on save.
where cargo >nul 2>nul || if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

powershell -NoProfile -Command "if (Get-NetTCPConnection -LocalPort %PORT% -State Listen -ErrorAction SilentlyContinue) { exit 1 }"
if errorlevel 1 (
  echo start-editor: port %PORT% is already in use. Run scripts\stop-editor.cmd first.
  exit /b 1
)

echo start-editor: building...
call npm run build:wasm || goto :failed

if not exist "%RUN%" mkdir "%RUN%"

echo start-editor: starting server on %URL%
powershell -NoProfile -Command ^
  "$p = Start-Process -FilePath node -ArgumentList '%CD%\node_modules\vite\bin\vite.js','--port','%PORT%','--strictPort' -WorkingDirectory '%CD%\client' -WindowStyle Hidden -RedirectStandardOutput '%RUN%\editor.log' -RedirectStandardError '%RUN%\editor.err.log' -PassThru;" ^
  "Set-Content -Path '%RUN%\editor.pid' -Value $p.Id;" ^
  "for ($i = 0; $i -lt 60; $i++) {" ^
  "  try { Invoke-WebRequest -Uri '%URL%' -UseBasicParsing -TimeoutSec 1 | Out-Null; exit 0 } catch { }" ^
  "  if ($p.HasExited) { exit 2 }" ^
  "  Start-Sleep -Milliseconds 500" ^
  "}; exit 3"
if errorlevel 1 (
  echo start-editor: server did not come up. See .run\editor.log and .run\editor.err.log
  call "%~dp0stop-editor.cmd" >nul
  exit /b 1
)

rem Start-Process (not cmd's `start`) so Edge doesn't inherit this script's output handles;
rem otherwise anything capturing our output would wait until the window is closed.
if exist "%EDGE%" (
  powershell -NoProfile -Command "Start-Process -FilePath '%EDGE%' -ArgumentList '--app=%URL%','--user-data-dir=%BROWSER_PROFILE%','--no-first-run','--no-default-browser-check'"
) else (
  echo start-editor: Edge not found; open %URL% yourself.
)

echo start-editor: running at %URL%  ^(stop with scripts\stop-editor.cmd^)
exit /b 0

:failed
echo start-editor: build failed.
exit /b 1
