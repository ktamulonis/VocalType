param([ValidateSet('all','workers','fast','baseline','installer')][string]$Stage='all')
# Run in PowerShell 7 on Windows x64 after npm ci.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location "$PSScriptRoot/.."
$env:GGML_NATIVE = 'OFF'
foreach ($flag in 'AVX','AVX2','FMA','F16C','BMI2','SSE42') {
    Set-Item "Env:GGML_$flag" OFF
}
if ($Stage -in 'all','workers') {
npm.cmd run build
New-Item -ItemType Directory -Force target | Out-Null
$archive = 'target/llama.tar.gz'
if (!(Test-Path $archive)) {
    curl.exe -fsSL --retry 3 https://codeload.github.com/ggml-org/llama.cpp/tar.gz/refs/tags/v1.2.0 -o $archive
}
if ((Get-FileHash $archive).Hash -ne '37b7738ab4410424bc0534720c39b9cfd0157f2ee99f971b2428f512c386f895') { throw 'Worker source checksum mismatch' }
tar.exe -xzf $archive -C target
cmake -S native -B target/native -G 'Visual Studio 17 2022' -A x64 "-DLLAMA_SOURCE=$PWD/target/llama.cpp-1.2.0"
cmake --build target/native --target vocal-clean --config Release --parallel 4
New-Item -ItemType Directory -Force target/windows-engines | Out-Null
cmake -S native -B target/native-fast -G 'Visual Studio 17 2022' -A x64 "-DLLAMA_SOURCE=$PWD/target/llama.cpp-1.2.0" -DGGML_AVX2=ON -DGGML_AVX=ON -DGGML_FMA=ON -DGGML_F16C=ON -DGGML_BMI2=ON -DGGML_SSE42=ON
cmake --build target/native-fast --target vocal-clean --config Release --parallel 4
Copy-Item target/native-fast/Release/vocal-clean.exe target/windows-engines/vocal-clean-avx2.exe -Force
}
foreach ($variant in 'ON','OFF') {
    if ($variant -eq 'ON' -and $Stage -notin 'all','fast') { continue }
    if ($variant -eq 'OFF' -and $Stage -notin 'all','baseline') { continue }
    foreach ($flag in 'AVX','AVX2','FMA','F16C','BMI2','SSE42') {
        Set-Item "Env:GGML_$flag" $variant
    }
    cargo clean --release -p whisper-rs-sys
    cargo build --release --locked --features custom-protocol
    if ($variant -eq 'ON') {
        Copy-Item target/release/vocal-type.exe target/windows-engines/vocal-type-avx2.exe -Force
    }
}
if ($Stage -in 'all','installer') {
cargo test --release --locked --features custom-protocol
npm.cmd run tauri -- build --config src-tauri/windows-package.json --bundles nsis -- --locked
$out = New-Item -Force -ItemType Directory target/windows-out
$setup = Get-ChildItem target/release/bundle/nsis/*-setup.exe | Select-Object -First 1
if (!$setup) { throw 'Installer missing' }
Copy-Item $setup.FullName $out
$hash = (Get-FileHash $setup.FullName).Hash.ToLower()
"$hash  $($setup.Name)" | Set-Content "$out/SHA256SUMS" -Encoding ascii
}
