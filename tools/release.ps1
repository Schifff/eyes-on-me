# Makes dist\EyesOnMe-Setup.exe, the one file that others need.
# Run from the project folder:  powershell -ExecutionPolicy Bypass -File tools\release.ps1
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
if (Select-String -Path CREDITS.md -Pattern 'TODO' -Quiet) { Write-Warning 'CREDITS.md still has a TODO: the creator of the 3D model must be named before you share her.' }
cmd /c "cargo test 2>&1" | Select-String '^error|panicked|FAILED|test result'
if ($LASTEXITCODE) { throw 'the tests fail, nothing was made' }
cmd /c "cargo build --release 2>&1" | Select-String '^(error|warning)|Finished'
if ($LASTEXITCODE) { throw 'the build fails, nothing was made' }
# One file must be enough on every PC, so she may not need the runtime of Microsoft C++ from outside.
if ([Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes("$PWD\target\release\eyes-on-me.exe")) -match 'VCRUNTIME140') { throw 'she needs VCRUNTIME140.dll, see .cargo\config.toml' }
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\release\eyes-on-me.exe dist\EyesOnMe-Setup.exe -Force -ErrorAction Stop
$file = Get-Item dist\EyesOnMe-Setup.exe
Write-Output "made: $($file.FullName), $([math]::Round($file.Length / 1MB)) MB"
Write-Output "SHA-256: $((Get-FileHash $file.FullName).Hash)"
