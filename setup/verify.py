import sys,subprocess,json,struct,runpy
from pathlib import Path
import numpy as np
import requests, soundfile as sf, io,tarfile
with requests.get('https://huggingface.co/datasets/google/fleurs/resolve/main/data/mn_mn/audio/test.tar.gz',stream=True,timeout=120) as r:
    r.raise_for_status()
    with tarfile.open(fileobj=r.raw,mode='r|gz') as archive:
        for entry in archive:
            if entry.isfile() and entry.name.endswith('.wav') and entry.size<3000000:
                x,rate=sf.read(io.BytesIO(archive.extractfile(entry).read()),dtype='float32')
                if rate==16000 and 48000<len(x)<130000:break
x=x.astype('<f4')
for model in ['moon','mn-whisper-base','mn-whisper-small','speaker.onnx']:
    exe=Path('local/python.exe') if sys.platform=='win32' else Path(sys.executable)
    folder=Path('local') if sys.platform=='win32' else Path('.')
    script=folder/('speaker.py' if model=='speaker.onnx' else 'local.py')
    p=subprocess.run([str(exe),'-I','-B',str(script),model],input=struct.pack('<I',len(x))+x.tobytes(),stdout=subprocess.PIPE,check=True,timeout=150)
    assert p.stdout[:4]==b'RD01'
    s=p.stdout[8:].decode()
    if model=='speaker.onnx':
        assert abs(np.linalg.norm(json.loads(s))-1)<0.01
        print('Embedding shape OK')
    else:
        print(model,s)
        assert any('а'<=c<='я' for c in s.lower())
