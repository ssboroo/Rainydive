"""WeSpeaker 16 kHz log-Mel speaker embeddings. No audio leaves memory."""
import sys,struct,json
from pathlib import Path
import numpy as np
import onnxruntime as rt
opt=rt.SessionOptions()
opt.intra_op_num_threads=2
session=rt.InferenceSession(str(Path(__file__).with_name('speaker.onnx')),opt,providers=['CPUExecutionProvider'])
mel=lambda f:1127*np.log1p(f/700)
edges=np.linspace(mel(20),mel(8000),82)
ramps=edges[:,None]-mel(np.arange(257)[None,:]*16000/512)
d=np.diff(edges)[:,None]
filters=np.maximum(0,np.minimum(-ramps[:-2]/d[:-1],ramps[2:]/d[1:]))
def vector(x):
    frames=np.lib.stride_tricks.sliding_window_view(x*32768,400)[::160]
    frames=frames-frames.mean(1,keepdims=True)
    frames-=0.97*np.pad(frames,((0,0),(1,0)),mode='edge')[:,:-1]
    power=abs(np.fft.rfft(frames*np.hamming(400),512))**2
    features=np.log(np.maximum(power@filters.T,1.2e-7))
    features-=features.mean(0,keepdims=True)
    y=session.run(None,{session.get_inputs()[0].name:features[None].astype('f')})[0].reshape(-1)
    return (y/max(np.linalg.norm(y),1e-9)).tolist()
stdin,out=sys.stdin.buffer,sys.stdout.buffer
out.write(b'RD01')
out.flush()
while header:=stdin.read(4):
    n=struct.unpack('<I',header)[0]
    if not 400<=n<=160000:break
    x=np.frombuffer(stdin.read(4*n),dtype='<f4')
    result=json.dumps(vector(x),allow_nan=False).encode()
    out.write(struct.pack('<I',len(result))+result)
    out.flush()
