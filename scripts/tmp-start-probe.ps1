$ErrorActionPreference = 'Continue'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Disposable GitHub runner only.' }
$t = Join-Path $env:RUNNER_TEMP 'probe'; New-Item -ItemType Directory $t -Force | Out-Null
function Procs($when) {
  Write-Host "--- $when"
  Get-Process | Where-Object { $_.Name -match '^freergb' } | ForEach-Object { Write-Host ("{0} pid={1} hwnd={2} title='{3}' session={4}" -f $_.Name,$_.Id,$_.MainWindowHandle,$_.MainWindowTitle,$_.SessionId) }
}
function StopAll { Get-Process | Where-Object { $_.Name -match '^freergb' } | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 1 }
function Windows($when) { Write-Host "--- windows $when"; Get-Process | Where-Object { $_.MainWindowHandle -ne 0 } | ForEach-Object { Write-Host ("{0} '{1}'" -f $_.Name,$_.MainWindowTitle) } }
Write-Host ((Get-CimInstance Win32_OperatingSystem).Caption + ' ' + [Environment]::OSVersion.Version)
Write-Host "session $((Get-Process -Id $PID).SessionId); LUA $((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System').EnableLUA)"
whoami /groups | Select-String 'Mandatory|S-1-5-32-544' | Out-Host
Get-Process explorer -ErrorAction SilentlyContinue | Format-Table Id,SessionId,StartTime | Out-Host
$setup = Join-Path $t 'setup.exe'
Invoke-WebRequest 'https://github.com/leotrax3d/freeRGB/releases/download/v0.1.0-beta.10/freeRGB-0.1.0-beta.10-windows-x86_64-setup.exe' -OutFile $setup
$p = Start-Process $setup -ArgumentList '/VERYSILENT',"/LOG=$t\setup.log" -PassThru; $null = $p.WaitForExit(120000); Write-Host "setup exit $($p.ExitCode)"
$app = "$env:ProgramFiles\freeRGB"; Get-ChildItem $app -Name | Out-Host
$since = Get-Date
# A virtual service answers first, so the launcher never opens hardware.
$d = Start-Process "$app\freergbd.exe" -ArgumentList '--no-hardware','--virtual-device','--no-state' -WindowStyle Hidden -PassThru; Start-Sleep 3
Start-Process "$app\freergb-gui.exe" -RedirectStandardError "$t\gui.err" -RedirectStandardOutput "$t\gui.out"; Start-Sleep 8; Procs 'gui directly'; Get-Content "$t\gui.err","$t\gui.out"
Get-ChildItem "$env:APPDATA\freeRGB" -Recurse -ErrorAction SilentlyContinue | ForEach-Object { Write-Host $_.FullName }
Get-Content "$env:APPDATA\freeRGB\gui-start" -ErrorAction SilentlyContinue
Get-Process freergb-gui,freergb-tray -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
Start-Process "$app\freergb-launcher.exe"; Start-Sleep 8; Procs 'launcher directly'
Get-Process freergb-gui,freergb-tray -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
Start-Process "$env:SystemRoot\explorer.exe" -ArgumentList "`"$app\freergb-launcher.exe`""; Start-Sleep 12; Procs 'explorer.exe <launcher>, as setup does'; Windows 'after explorer'
Get-Process freergb-gui,freergb-tray -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
try {
  $hwnd = 0; $desktop = (New-Object -ComObject Shell.Application).Windows().FindWindowSW(0,0,8,[ref]$hwnd,1)
  Write-Host "desktop found: $($null -ne $desktop)"
  $desktop.Document.Application.ShellExecute("$app\freergb-launcher.exe",'',$app,'open',1); Start-Sleep 10; Procs 'desktop COM ShellExecute'
} catch { Write-Host "COM: $_" }
StopAll
Write-Host '=== application errors'; Get-WinEvent -FilterHashtable @{LogName='Application';StartTime=$since;Level=1,2} -ErrorAction SilentlyContinue | Select-Object -First 6 | ForEach-Object { Write-Host $_.Message }

Write-Host '=== PawnIO'
$pio = Join-Path $t 'PawnIO_setup.exe'
Invoke-WebRequest 'https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe' -OutFile $pio
if ((Get-FileHash $pio).Hash -ne '1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032') { throw 'hash' }
function Run($file,$list) { $w=[Diagnostics.Stopwatch]::StartNew(); $p = Start-Process $file -ArgumentList $list -PassThru; $seen=@{}
  while (-not $p.HasExited -and $w.Elapsed.TotalSeconds -lt 60) { $p.Refresh(); if ($p.MainWindowHandle -ne 0) { $seen[$p.MainWindowTitle]=1 }; Start-Sleep -Milliseconds 50 }
  if (-not $p.HasExited) { $p.Kill(); Write-Host "$list TIMEOUT windows=$($seen.Keys -join '|')" } else { Write-Host "$list exit=$($p.ExitCode) after $($w.Elapsed.TotalSeconds)s windows='$($seen.Keys -join '|')'" } }
Run $pio @('-install','-silent')
Get-Service PawnIO -ErrorAction SilentlyContinue | Format-List Name,Status,StartType | Out-Host
$k = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO' -ErrorAction SilentlyContinue; $k | Format-List | Out-Host
Run $pio @('-install','-silent')
$q = $k.QuietUninstallString; Write-Host "quiet: $q"
if ($k.InstallLocation) { Get-ChildItem $k.InstallLocation -Name | Out-Host; Run (Join-Path $k.InstallLocation 'uninstall.exe') @('-uninstall','-silent') }
Start-Sleep 2; Get-Service PawnIO -ErrorAction SilentlyContinue | Format-List Name,Status | Out-Host
Write-Host "key left: $(Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO')"
exit 0
