# Fetches the official whisper.cpp Windows x64 CPU build, Microsoft ONNX Runtime
# (for offline Chimege Sonur Mongolian TTS), and Chimege Sonur lightweight ONNX
# Mongolian voice (female1_80, 3.2 MB), staging them for the Windows installer.
#
# Outputs:
#   src-tauri/sidecar-bundle/bin/{rainydive-speech.exe, whisper.dll, ggml*.dll, onnxruntime.dll}
#   src-tauri/sidecar-bundle/tools/whisper-quantize.exe  (build-time only; not bundled)
#   src-tauri/sidecar-bundle/tts/{female1_80.onnx, female1_80_vocoder.onnx}
[CmdletBinding()]
param(
    [string]$Tag = "b5907",
    [string]$Asset = "whisper-bin-x64.zip",
    [string]$Sha256 = "ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b",
    [string]$OrtVersion = "1.22.0"
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
$PSDefaultParameterValues = @{
    'Invoke-WebRequest:MaximumRetryCount' = 3
    'Invoke-WebRequest:RetryIntervalSec' = 3
}

$repoRoot = Split-Path -Parent $PSScriptRoot
$bundleRoot = Join-Path $repoRoot "src-tauri/sidecar-bundle"
$OutDir = Join-Path $bundleRoot "bin"
$toolsDir = Join-Path $bundleRoot "tools"
$ttsDir = Join-Path $bundleRoot "tts"

$url = "https://github.com/ggml-org/whisper.cpp/releases/download/$Tag/$Asset"
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("rainydive-whisper-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $work | Out-Null

try {
    # --- 1. whisper.cpp sidecar + whisper-quantize.exe ---
    $zip = Join-Path $work $Asset
    Write-Host "Downloading $url"
    Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing

    $actual = (Get-FileHash -Algorithm SHA256 -Path $zip).Hash.ToLower()
    if ($actual -ne $Sha256.ToLower()) {
        throw "SHA-256 mismatch for $Asset (expected $Sha256, got $actual)"
    }
    Write-Host "SHA-256 verified: $actual"

    $extract = Join-Path $work "extract"
    Expand-Archive -Path $zip -DestinationPath $extract -Force

    $cli = Get-ChildItem -Path $extract -Recurse -File -Filter "whisper-cli.exe" | Select-Object -First 1
    if (-not $cli) { throw "whisper-cli.exe not found inside $Asset" }
    $srcDir = $cli.Directory.FullName

    New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
    New-Item -ItemType Directory -Force -Path $toolsDir | Out-Null
    New-Item -ItemType Directory -Force -Path $ttsDir | Out-Null

    Copy-Item $cli.FullName (Join-Path $OutDir "rainydive-speech.exe")
    $dlls = Get-ChildItem -Path $srcDir -File | Where-Object {
        $_.Name -in @("whisper.dll", "ggml.dll", "ggml-base.dll") -or $_.Name -like "ggml-cpu-*.dll"
    }
    if (-not ($dlls | Where-Object { $_.Name -like "ggml-cpu-*.dll" })) {
        throw "Missing whisper.cpp CPU backend in $Asset"
    }
    foreach ($required in @("whisper.dll", "ggml.dll", "ggml-base.dll")) {
        if ($required -notin $dlls.Name) { throw "Required DLL missing: $required" }
    }
    foreach ($d in $dlls) { Copy-Item $d.FullName $OutDir }

    # Keep the quantizer and its DLLs outside the installer resources.
    $quant = Get-ChildItem -Path $extract -Recurse -File -Filter "whisper-quantize.exe" | Select-Object -First 1
    if (-not $quant) { throw "whisper-quantize.exe not found inside $Asset" }
    Copy-Item $quant.FullName (Join-Path $toolsDir "whisper-quantize.exe")
    foreach ($d in $dlls) { Copy-Item $d.FullName $toolsDir }
    Write-Host "Staged build-time whisper-quantize.exe"

    $exe = Join-Path $OutDir "rainydive-speech.exe"
    if ($IsWindows -or $env:OS -eq "Windows_NT") {
        & $exe --help *> $null
        if ($LASTEXITCODE -ne 0) { throw "rainydive-speech.exe --help failed with exit code $LASTEXITCODE" }
        Write-Host "rainydive-speech.exe --help exited cleanly"
    }

    # --- 2. Microsoft ONNX Runtime (onnxruntime.dll) for Chimege Sonur offline Mongolian TTS ---
    $ortUrl = "https://github.com/microsoft/onnxruntime/releases/download/v$OrtVersion/onnxruntime-win-x64-$OrtVersion.zip"
    $ortZip = Join-Path $work "onnxruntime.zip"
    Write-Host "Downloading $ortUrl"
    Invoke-WebRequest -Uri $ortUrl -OutFile $ortZip -UseBasicParsing
    $ortExtract = Join-Path $work "ort"
    Expand-Archive -Path $ortZip -DestinationPath $ortExtract -Force
    $ortDll = Get-ChildItem -Path $ortExtract -Recurse -File -Filter "onnxruntime.dll" | Select-Object -First 1
    if (-not $ortDll) { throw "onnxruntime.dll not found inside onnxruntime zip" }
    Copy-Item $ortDll.FullName (Join-Path $OutDir "onnxruntime.dll")
    Write-Host "Staged onnxruntime.dll ($((Get-Item (Join-Path $OutDir 'onnxruntime.dll')).Length) bytes)"

    # --- 2b. Silero VAD ONNX (optional at runtime; RMS fallback if missing) ---
    $modelsDir = Join-Path $bundleRoot "models"
    New-Item -ItemType Directory -Force -Path $modelsDir | Out-Null
    $vadOut = Join-Path $work "silero_vad.onnx"
    $vadUrl = "https://github.com/snakers4/silero-vad/raw/master/src/silero_vad/data/silero_vad.onnx"
    $vadSha = "f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31"
    Write-Host "Downloading $vadUrl"
    Invoke-WebRequest -Uri $vadUrl -OutFile $vadOut -UseBasicParsing
    $vadActual = (Get-FileHash -Algorithm SHA256 -Path $vadOut).Hash.ToLower()
    if ($vadActual -ne $vadSha) { throw "Silero VAD SHA-256 mismatch (expected $vadSha, got $vadActual)" }
    Copy-Item $vadOut $modelsDir
    Write-Host "Staged Silero VAD ($((Get-Item $vadOut).Length) bytes)"

    # --- 3. Chimege Sonur lightweight offline Mongolian ONNX TTS voice (female1_80, ~3.2 MB) ---
    $sonurUrl = "https://sonur.chimege.com/files/c15_tts_library.zip"
    $sonurZip = Join-Path $work "c15_tts_library.zip"
    Write-Host "Downloading $sonurUrl (extracting female1_80 lightweight voice)"
    Invoke-WebRequest -Uri $sonurUrl -OutFile $sonurZip -UseBasicParsing
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [System.IO.Compression.ZipFile]::OpenRead($sonurZip)
    try {
        foreach ($want in @("female1_80.onnx", "female1_80_vocoder.onnx")) {
            $entry = $archive.Entries | Where-Object { $_.Name -eq $want } | Select-Object -First 1
            if (-not $entry) { throw "Chimege Sonur voice file missing in zip: $want" }
            $dest = Join-Path $ttsDir $want
            [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $dest, $true)
            Write-Host "Staged Chimege Sonur TTS: $want ($((Get-Item $dest).Length) bytes)"
        }
    } finally {
        $archive.Dispose()
    }

    Set-Content -Path (Join-Path $OutDir "WHISPER_VERSION.txt") -Value "ggml-org/whisper.cpp $Tag $Asset sha256=$actual | onnxruntime=$OrtVersion | chimege-sonur=female1_80" -Encoding ascii
    Get-ChildItem -Path $OutDir | Select-Object Name, Length | Format-Table -AutoSize | Out-String | Write-Host
    Get-ChildItem -Path $ttsDir | Select-Object Name, Length | Format-Table -AutoSize | Out-String | Write-Host
}
finally {
    if (Test-Path $work) { Remove-Item -Recurse -Force $work }
}
