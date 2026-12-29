# The Windows installer run silently while Filewirl is open for the first time:
# installing again and uninstalling must both finish, and leave nothing behind.
# Windows still has a program's file open just after its first start, which
# stopped the uninstaller of 1.1.0. Run on a machine that never had Filewirl.
param([Parameter(Mandatory)][string]$Installer)
$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:LOCALAPPDATA 'Filewirl Studio'; $app = Join-Path $dir 'filewirl-studio.exe'; $failed = 0
function Say($ok, $what) { if ($ok) { "ok   $what" } else { "FAIL $what"; $script:failed = 1 } }
function Open-Filewirl { $p = Start-Process $app -PassThru; Start-Sleep 12; if ($p.HasExited) { throw 'Filewirl did not stay open' } }
function Remove-Filewirl($when) {
  $clock = [Diagnostics.Stopwatch]::StartNew()
  Start-Process (Join-Path $dir 'uninstall.exe') -ArgumentList '/S' -Wait
  while ((Test-Path $app) -and $clock.Elapsed.TotalSeconds -lt 45) { Start-Sleep -Milliseconds 250 }
  Say (-not (Test-Path $app)) ("uninstalls {0} ({1:n1} s)" -f $when, $clock.Elapsed.TotalSeconds)
  Start-Sleep 2
  Say (-not (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' -ErrorAction SilentlyContinue | Where-Object DisplayName -match 'Filewirl')) 'no entry stays in Installed apps'
}
if (Test-Path $app) { throw 'Filewirl is already installed here' }
$p = Start-Process $Installer -ArgumentList '/S' -Wait -PassThru; Say ($p.ExitCode -eq 0) 'installs'
Start-Sleep 2; Get-Process filewirl-studio -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
Open-Filewirl; Remove-Filewirl 'while open for the first time'
$p = Start-Process $Installer -ArgumentList '/S' -Wait -PassThru; Say ($p.ExitCode -eq 0) 'installs again'
Start-Sleep 2; Open-Filewirl
$p = Start-Process $Installer -ArgumentList '/S', '/UPDATE' -Wait -PassThru; Say ($p.ExitCode -eq 0) "updates while open (exit code $($p.ExitCode))"
Start-Sleep 2; Get-Process filewirl-studio -ErrorAction SilentlyContinue | Stop-Process -Force
Remove-Filewirl 'while closed'
exit $failed
