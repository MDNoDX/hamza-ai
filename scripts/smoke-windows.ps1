# Installs the built setup silently, starts HAMZA, checks that it keeps running with a window and
# its database, then uninstalls it. For CI and test machines: it uses the real user profile.
$ErrorActionPreference = "Stop"
$setup = Get-ChildItem target/release/bundle/nsis/*-setup.exe | Select-Object -First 1
if (-not $setup) { throw "no installer in target/release/bundle/nsis" }
"installer: $($setup.Name), $([math]::Round($setup.Length / 1MB, 1)) MB"
$install = Start-Process $setup.FullName -ArgumentList "/S" -Wait -PassThru
if ($install.ExitCode -ne 0) { throw "the installer ended with $($install.ExitCode)" }
$dir = Join-Path $env:LOCALAPPDATA "HAMZA"
$exe = Join-Path $dir "hamza-desktop.exe"
if (-not (Test-Path $exe)) { throw "not installed: $exe" }

$app = Start-Process $exe -PassThru
Start-Sleep -Seconds 15
$app.Refresh()
if ($app.HasExited) { throw "HAMZA ended by itself with $($app.ExitCode)" }
if ($app.MainWindowHandle -eq 0) { throw "HAMZA has no window" }
$db = Join-Path $env:APPDATA "ai.hamza.desktop\hamza.db"
if (-not (Test-Path $db)) { throw "no database: $db" }
"running: '$($app.MainWindowTitle)', $([math]::Round($app.WorkingSet64 / 1MB)) MB"

# A second start must hand over to the first one.
$second = Start-Process $exe -PassThru
if (-not $second.WaitForExit(15000)) { throw "a second HAMZA kept running" }
"second start handed over"

Stop-Process -Id $app.Id
Start-Sleep -Seconds 2
$remove = Start-Process (Join-Path $dir "uninstall.exe") -ArgumentList "/S" -Wait -PassThru
Start-Sleep -Seconds 5
if (Test-Path $exe) { throw "still there after uninstall ($($remove.ExitCode))" }
"uninstalled"
