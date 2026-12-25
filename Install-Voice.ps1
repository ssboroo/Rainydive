$ErrorActionPreference = 'Stop'
$ProgressPreference = "SilentlyContinue"
$target = Join-Path $PSScriptRoot 'rainy-mn.bin'
$expected = 'MODEL_HASH'
if (Test-Path -LiteralPath $target) {
    if ((Get-FileHash -LiteralPath $target).Hash -ne $expected) { throw 'Unexpected existing model. Move it before installing.' }
} else {
    $tmp = "$target.$([guid]::NewGuid()).part"
    try {
        curl.exe --fail --location --retry 3 --output $tmp 'https://github.com/ssboroo/Rainydive/releases/download/v0.17.0-beta.1/rainy-mn.bin'
        if ($LASTEXITCODE -ne 0) { throw "Model download failed." }
        if ((Get-FileHash -LiteralPath $tmp).Hash -ne $expected) { throw 'Model checksum mismatch.' }
        [IO.File]::Move($tmp, $target)
    } finally {
        if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp }
    }
}
Write-Host 'Model ready. Start Rainydive with --voice or press F8.'
