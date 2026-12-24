$ErrorActionPreference = 'Stop'
$ProgressPreference = "SilentlyContinue"
$target = Join-Path $PSScriptRoot 'ggml-small.bin'
$expected = '1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b'
if (Test-Path -LiteralPath $target) {
    if ((Get-FileHash -LiteralPath $target).Hash -ne $expected) { throw 'Unexpected existing model. Move it before installing.' }
} else {
    $tmp = "$target.$([guid]::NewGuid()).part"
    try {
        curl.exe --fail --location --retry 3 --output $tmp 'https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin'
        if ($LASTEXITCODE -ne 0) { throw "Model download failed." }
        if ((Get-FileHash -LiteralPath $tmp).Hash -ne $expected) { throw 'Model checksum mismatch.' }
        [IO.File]::Move($tmp, $target)
    } finally {
        if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp }
    }
}
Write-Host 'Model ready. Start Rainydive with --voice or press F8.'
