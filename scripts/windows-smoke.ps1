# Only on disposable Windows CI runners. Never replace an existing user model.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Requires a clean CI runner' }
$setup = Get-ChildItem target/windows-out/*-setup.exe | Select-Object -First 1
$dir = Join-Path $env:RUNNER_TEMP 'VocalTypeTest'
$data = Join-Path $env:APPDATA 'com.ktamulonis.vocaltype'
New-Item -ItemType Directory $data | Out-Null
$installer = Start-Process $setup.FullName -ArgumentList "/S /D=$dir" -PassThru
if (!$installer.WaitForExit(120000) -or $installer.ExitCode -ne 0) { throw 'Silent installation failed' }
$worker = Join-Path $dir 'vocal-clean.exe'
if (!(Test-Path $worker)) { throw 'Missing cleanup worker' }
$check = Start-Process $worker -Wait -PassThru
if ($check.ExitCode -ne 2) { throw 'Worker startup failed' }
$model = Join-Path $data 'ggml-base.bin'
curl.exe -fsSL --retry 3 --max-time 180 https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base.bin -o $model
if ((Get-FileHash $model).Hash -ne '60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe') { throw 'Whisper checksum mismatch' }
$env:VOCALTYPE_SMOKE = '1'
$exe = Get-ChildItem "$dir/*.exe" | Where-Object { $_.BaseName -in @('vocal-type','VocalType') }
if (!$exe) { throw 'Missing app executable' }
$process = Start-Process $exe.FullName -PassThru
if (!$process.WaitForExit(90000) -or $process.ExitCode -ne 0) { throw 'WebView, model or shortcut startup failed' }
Write-Output 'Verified installed worker startup, Whisper Base, WebView IPC and shortcut registration.'
