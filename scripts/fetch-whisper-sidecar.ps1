# Fetches the official whisper.cpp Windows x64 CPU build and stages it as the
# RAINYDIVE offline speech sidecar (rainydive-speech.exe) for the Windows installer.
#
# Pinned release: ggml-org/whisper.cpp b5907 (the nightly build referenced by the
# latest stable tag v1.9.6; the v1.9.x tags themselves ship no binary assets).
# Output: src-tauri/sidecar-bundle/bin/{rainydive-speech.exe, whisper.dll, ggml.dll,
#         ggml-base.dll, ggml-cpu-*.dll}
[CmdletBinding()]
param(
    [string]$Tag = "b5907",
    [string]$Asset = "whisper-bin-x64.zip",
    [string]$Sha256 = "ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b",
    [string]$OutDir = ""
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$repoRoot = Split-Path -Parent $PSScriptRoot
if (-not $OutDir) { $OutDir = Join-Path $repoRoot "src-tauri/sidecar-bundle/bin" }
$url = "https://github.com/ggml-org/whisper.cpp/releases/download/$Tag/$Asset"
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("rainydive-whisper-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $work | Out-Null

try {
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

    if (Test-Path $OutDir) { Remove-Item -Recurse -Force $OutDir }
    New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

    Copy-Item $cli.FullName (Join-Path $OutDir "rainydive-speech.exe")
    # whisper-cli.exe imports whisper.dll -> ggml.dll / ggml-base.dll, and ggml loads
    # the CPU-specific ggml-cpu-*.dll backends dynamically, so ship all of them.
    $dlls = Get-ChildItem -Path $srcDir -File | Where-Object {
        $_.Name -in @("whisper.dll", "ggml.dll", "ggml-base.dll") -or $_.Name -like "ggml-cpu-*.dll"
    }
    foreach ($d in $dlls) { Copy-Item $d.FullName $OutDir }
    foreach ($required in @("whisper.dll", "ggml.dll", "ggml-base.dll")) {
        if (-not (Test-Path (Join-Path $OutDir $required))) { throw "Required DLL missing: $required" }
    }

    $exe = Join-Path $OutDir "rainydive-speech.exe"
    if ($IsWindows -or $env:OS -eq "Windows_NT") {
        & $exe --help *> $null
        if ($LASTEXITCODE -ne 0) { throw "rainydive-speech.exe --help failed with exit code $LASTEXITCODE" }
        Write-Host "rainydive-speech.exe --help exited cleanly"
    }

    Set-Content -Path (Join-Path $OutDir "WHISPER_VERSION.txt") -Value "ggml-org/whisper.cpp $Tag $Asset sha256=$actual" -Encoding ascii
    Get-ChildItem -Path $OutDir | Select-Object Name, Length | Format-Table -AutoSize | Out-String | Write-Host
}
finally {
    if (Test-Path $work) { Remove-Item -Recurse -Force $work }
}
