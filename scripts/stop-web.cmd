@echo off
rem Stops what scripts\start-web.cmd started, then checks that it is really gone:
rem the game's browser window is closed, the server process has exited, and the port is free.
rem Exit code 0 = everything stopped; 1 = something is still running.
setlocal
cd /d "%~dp0.."

set "PORT=4173"
set "RUN=%CD%\.run"

powershell -NoProfile -Command ^
  "$gameProfile = '%RUN%\browser-profile';" ^
  "$pidFile = '%RUN%\server.pid';" ^
  "function Get-GameBrowser { @(Get-CimInstance Win32_Process | Where-Object { $_.Name -eq 'msedge.exe' -and $_.CommandLine -and $_.CommandLine.Contains($gameProfile) }) }" ^
  "function Get-Listener { @(Get-NetTCPConnection -LocalPort %PORT% -State Listen -ErrorAction SilentlyContinue) }" ^
  "function Test-Server { [bool]($serverPid -and (Get-Process -Id $serverPid -ErrorAction SilentlyContinue)) }" ^
  "$serverPid = $null; if (Test-Path $pidFile) { $serverPid = [int](Get-Content $pidFile) };" ^
  "Get-GameBrowser | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue };" ^
  "if (Test-Server) { & taskkill.exe /PID $serverPid /T /F | Out-Null };" ^
  "for ($i = 0; $i -lt 20; $i++) {" ^
  "  if ((Get-GameBrowser).Count -eq 0 -and -not (Test-Server) -and (Get-Listener).Count -eq 0) { break };" ^
  "  Start-Sleep -Milliseconds 250" ^
  "};" ^
  "$ok = $true;" ^
  "$browser = Get-GameBrowser;" ^
  "if ($browser.Count) { Write-Host ('FAIL  game window still open: ' + $browser.Count + ' msedge processes'); $ok = $false } else { Write-Host 'OK    game window closed' };" ^
  "if (Test-Server) { Write-Host ('FAIL  server process ' + $serverPid + ' still running'); $ok = $false } else { Write-Host 'OK    server process stopped' };" ^
  "$listener = Get-Listener;" ^
  "if ($listener.Count) { Write-Host ('FAIL  port %PORT% still open, owned by PID ' + $listener[0].OwningProcess); $ok = $false } else { Write-Host 'OK    port %PORT% closed' };" ^
  "if ($ok) { Remove-Item $pidFile -ErrorAction SilentlyContinue; exit 0 } else { exit 1 }"

if errorlevel 1 (
  echo stop-web: something is still running.
  exit /b 1
)
echo stop-web: stopped.
exit /b 0
