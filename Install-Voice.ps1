$ErrorActionPreference = 'Stop'
$ProgressPreference = "SilentlyContinue"
$target = Join-Path $PSScriptRoot 'ggml-large-v3-turbo-q5_0.bin'
$expected = '394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2'
if (Test-Path -LiteralPath $target) {
    if ((Get-FileHash -LiteralPath $target).Hash -ne $expected) { throw 'Unexpected existing model. Move it before installing.' }
} else {
    $tmp = "$target.$([guid]::NewGuid()).part"
    try {
        curl.exe --fail --location --retry 3 --output $tmp 'https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin'
        if ($LASTEXITCODE -ne 0) { throw "Model download failed." }
        if ((Get-FileHash -LiteralPath $tmp).Hash -ne $expected) { throw 'Model checksum mismatch.' }
        [IO.File]::Move($tmp, $target)
    } finally {
        if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp }
    }
}
Write-Host 'Model ready. Start Rainydive with --voice or press F8.'
