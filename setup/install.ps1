$ErrorActionPreference='Stop'
Copy-Item target/Rainydive.ico dist/
$compiler = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'
if (!(Test-Path $compiler)){choco install innosetup -y --no-progress}
& $compiler setup/Rainydive.iss
if ($LASTEXITCODE){throw 'Installer compilation failed'}
$install=Join-Path $env:RUNNER_TEMP 'Rainydive Test'
$result=Start-Process ./Rainydive-Setup-x64.exe -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /TYPE=full /DIR=`"$install`"" -Wait -PassThru
if ($result.ExitCode){throw 'Installation failed'}
foreach($f in 'rainydive.exe','rainy-mn.bin','local/python.exe','local/speaker.onnx','local/moon/enc.onnx','local/mn-whisper-base/onnx/encoder_model_q4.onnx','local/mn-whisper-small/onnx/encoder_model_q4.onnx'){
  if (!(Test-Path (Join-Path $install $f))){throw "Missing $f"}
}
foreach($model in 'moon','mn-whisper-base','mn-whisper-small'){
  $env:RAINY_MODEL=$model
  $test=Start-Process (Join-Path $install 'rainydive.exe') -ArgumentList '--check-model' -Wait -PassThru
  if ($test.ExitCode){throw "Failed $model"}
}
$result=Start-Process (Join-Path $install 'unins000.exe') -ArgumentList '/VERYSILENT /NORESTART' -Wait -PassThru
if ($result.ExitCode){throw 'Uninstall failed'}
Get-FileHash Rainydive-Setup-x64.exe | ForEach-Object { "$($_.Hash)  Rainydive-Setup-x64.exe" } | Add-Content SHA256SUMS.txt -Encoding ascii
