# Records new and changed lines with Kokoro, then finishes the sound with finish_voice.py.
# Run from the project folder after changing her lines:
#   powershell -ExecutionPolicy Bypass -File tools\record_voice.ps1
# The first time, get the recorder with: npm install --prefix tools\kokoro
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
cmd /c "cargo test list_lines -- --ignored 2>&1" | Select-String '^error|test result'
Push-Location tools\kokoro
node record.mjs
$ok = $LASTEXITCODE -eq 0
Pop-Location
if (-not $ok) { throw 'record.mjs failed' }
python tools\finish_voice.py
if ($LASTEXITCODE) { throw 'finish_voice.py failed' }
