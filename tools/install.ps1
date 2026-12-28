# Builds the program and puts it into app\, from where Windows starts it.
# Run from the project folder:  powershell -ExecutionPolicy Bypass -File tools\install.ps1
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
cmd /c "cargo test 2>&1" | Select-String '^error|panicked|FAILED|test result'
if ($LASTEXITCODE) { throw 'the tests fail, nothing installed' }
cmd /c "cargo build --release 2>&1" | Select-String '^(error|warning)|Finished'
if ($LASTEXITCODE) { throw 'the build fails, nothing installed' }
New-Item -ItemType Directory -Force app | Out-Null
try { Copy-Item target\release\eyes-on-me.exe app\eyes-on-me.exe -Force -ErrorAction Stop }
catch { throw 'She is running. Quit her from the tray icon, then run this again.' }
Write-Output "installed: $((Get-Item app\eyes-on-me.exe).FullName)"
