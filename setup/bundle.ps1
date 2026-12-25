$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
curl.exe -fsSL --retry 3 https://www.python.org/ftp/python/3.11.9/python-3.11.9-embed-amd64.zip -o python.zip
if ($LASTEXITCODE) {throw 'Python download failed'}
Expand-Archive python.zip local -Force
Copy-Item setup/local.py,setup/speaker.py local/
@('python311.zip','.','Lib\site-packages','import site') | Set-Content local/python311._pth -Encoding ascii
python -m pip install --only-binary=:all: --no-compile --target local/Lib/site-packages numpy==1.26.4 onnxruntime==1.22.1 sentencepiece==0.2.1 tokenizers==0.21.4
if ($LASTEXITCODE){throw 'Runtime failed'}
Copy-Item local/moon/LICENSE.txt local/Apache-2.0.txt
'WeSpeaker voxceleb ResNet34 ff1ac5b, Apache 2.0 https://huggingface.co/Wespeaker/wespeaker-voxceleb-resnet34' | Set-Content local/NOTICE.txt
python -m pip install soundfile numpy requests
python setup/verify.py
if ($LASTEXITCODE){throw 'Local speech check failed'}
