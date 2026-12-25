# Prepare verified public speech and model fixtures on disposable CI runners.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
New-Item -ItemType Directory -Force target | Out-Null
$model = Join-Path $PWD 'target/base.bin'
curl.exe -fsSL --retry 3 --max-time 180 https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base.bin -o $model
if ((Get-FileHash $model).Hash -ne '60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe') { throw 'Whisper checksum mismatch' }
curl.exe -fsSL --retry 3 --max-time 120 https://codeload.github.com/ggml-org/whisper.cpp/tar.gz/refs/tags/v1.7.6 -o target/speech.tar.gz
tar.exe -xzf target/speech.tar.gz -C target --strip-components 2 whisper.cpp-1.7.6/samples/jfk.wav
if ((Get-FileHash target/jfk.wav).Hash -ne '59dfb9a4acb36fe2a2affc14bacbee2920ff435cb13cc314a08c13f66ba7860e') { throw 'Speech checksum mismatch' }
# This exact WAV has a 78-byte header and 11 seconds of mono 16 kHz PCM.
$wav = [IO.File]::ReadAllBytes("$PWD/target/jfk.wav")
[IO.File]::WriteAllBytes("$PWD/target/jfk.pcm", [byte[]]$wav[78..($wav.Length-1)])
"MODEL=$model" >> $env:GITHUB_ENV
"VT_BENCHMARK=1" >> $env:GITHUB_ENV
