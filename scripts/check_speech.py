"""Small decoding smoke test, never connected to desktop control."""
import csv, io, re, struct, subprocess, tarfile, time
from pathlib import Path
import requests, soundfile as sf
import numpy as np

# Google FLEURS, Mongolian test split, CC BY 4.0
# https://huggingface.co/datasets/google/fleurs
base='https://huggingface.co/datasets/google/fleurs/resolve/main/data/mn_mn/'
def samples():
    response=requests.get(base+'test.tsv',timeout=60)
    response.raise_for_status()
    targets={r[1]:r[3] for r in csv.reader(io.StringIO(response.content.decode()),delimiter='\t',quoting=csv.QUOTE_NONE) if len(r)>=4}
    with requests.get(base+'audio/test.tar.gz',stream=True,timeout=120) as data:
        data.raise_for_status()
        with tarfile.open(fileobj=data.raw,mode='r|gz') as archive:
            for entry in archive:
                name=Path(entry.name).name
                if name not in targets or not entry.isfile() or entry.size>4000000:continue
                audio,sr=sf.read(io.BytesIO(archive.extractfile(entry).read()),dtype='float32')
                if sr==16000 and audio.ndim==1 and 16000<=len(audio)<=140800:
                    yield targets[name], audio
def words(s):
    return re.findall('[а-яёөү]+',s.lower())
def errors(a,b):
    d=list(range(len(b)+1))
    for i,x in enumerate(a):
        row=[i+1]
        for j,y in enumerate(b):
            row.append(min(row[-1]+1,d[j+1]+1,d[j]+(x!=y)))
        d=row
    return d[-1]
exe=next(Path('dist').rglob('rainydive-speech.exe')).resolve()
worker=subprocess.Popen([str(exe)],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
try:
    assert worker.stdout.read(4)==b'RD01'
    count,total,err=0,0,0
    for reference,audio in samples():
        data=np.pad(audio,(5120,11200)).astype('<f4')
        t=time.perf_counter()
        worker.stdin.write(struct.pack('<I',len(data))+data.tobytes())
        worker.stdin.flush()
        n=struct.unpack('<I',worker.stdout.read(4))[0]
        text=worker.stdout.read(n).decode()
        print('Reference',reference,'Decoded',text,'seconds',round(time.perf_counter()-t,2),flush=True)
        total+=len(words(reference))
        err+=errors(words(reference),words(text))
        count+=1
        if count==6: break
    print('FLEURS mn_mn',count,'clips',total,'words',err,'edits')
    assert count==6 and total and err<total
finally:
    worker.kill()
    worker.wait()
