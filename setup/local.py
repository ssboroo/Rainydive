"""Local Rainydive ONNX speech engines. Stdio only."""
import sys,struct,json
from pathlib import Path
import numpy as np
import onnxruntime as rt

root=Path(__file__).resolve().parent
name=sys.argv[1]
assert name in ('moon','mn-whisper-base','mn-whisper-small')
folder=root/name
options=rt.SessionOptions()
options.intra_op_num_threads=3
def session(file):
    return rt.InferenceSession(str(folder/file),options,providers=['CPUExecutionProvider'])
if name=='moon':
    import sentencepiece as spm
    sp=spm.SentencePieceProcessor(model_proto=(folder/'mn_bpe.model').read_bytes())
    enc=session('enc.onnx')
    dec=session('dec.onnx')
    def decode(x):
        memory=enc.run(None,{'audio':x[None,:]})[0]
        ids=[1]
        for _ in range(min(180,24+len(x)//900)):
            v=int(dec.run(None,{'ids':np.array([ids],np.int64),'memory':memory})[0].argmax())
            if v==2:break
            ids.append(v)
        return sp.decode([i-3 for i in ids if i>=3])
else:
    from tokenizers import Tokenizer
    tokenizer=Tokenizer.from_file(str(folder/'tokenizer.json'))
    config=json.loads((folder/'config.json').read_text())
    generation=json.loads((folder/'generation_config.json').read_text())
    enc=session('onnx/encoder_model_q4.onnx')
    dec=session('onnx/decoder_model_merged_quantized.onnx')
    heads=config['decoder_attention_heads']
    width=config['d_model']//heads
    prompt=[tokenizer.token_to_id('<|'+s+'|>') for s in ['startoftranscript','mn','transcribe','notimestamps']]
    assert None not in prompt
    # Slaney 80-band filters at 16 kHz, periodic Hann and 10 ms hop.
    edges=np.linspace(0,15+np.log(8)*27/np.log(6.4),82)
    hz=np.where(edges<15,edges*200/3,1000*np.exp((edges-15)*np.log(6.4)/27))
    ramps=hz[:,None]-np.arange(201)[None,:]*40
    diff=np.diff(hz)[:,None]
    bank=(np.maximum(0,np.minimum(-ramps[:-2]/diff[:-1],ramps[2:]/diff[1:]))*2/(diff[1:]+diff[:-1])).astype('f')
    def decode(x):
        x=np.pad(x,(0,480000-len(x)))
        frames=np.lib.stride_tricks.sliding_window_view(np.pad(x,200,mode='reflect'),400)[::160][:-1]
        power=abs(np.fft.rfft(frames*np.hanning(401)[:-1]))**2
        mel=np.log10(np.maximum(bank@power.T.astype('f'),1e-10))
        features=((np.maximum(mel,mel.max()-8)+4)/4).astype('f')
        mem=enc.run(None,{enc.get_inputs()[0].name:features[None]})[0]
        past={v.name:np.empty((1,heads,0,width),np.float32) for v in dec.get_inputs() if v.name.startswith('past_key_values')}
        ids=[]
        for i in range(min(128,20+len(features[0])//24)):
            feed={'input_ids':np.array([prompt if not ids else ids[-1:]],np.int64),'encoder_hidden_states':mem,'use_cache_branch':np.array([bool(ids)]),**past}
            outs=dec.run(None,{v.name:feed[v.name] for v in dec.get_inputs()})
            logits=outs[0][0,-1]
            logits[50258:]=-np.inf
            logits[generation.get('suppress_tokens') or []]=-np.inf
            word=int(logits.argmax())
            if word==50257:break
            ids.append(word)
            for v,value in zip(dec.get_outputs()[1:],outs[1:]):
                key=v.name.replace('present.','past_key_values.')
                if key in past and (not i or '.encoder.' not in key):past[key]=value
        return tokenizer.decode(ids,skip_special_tokens=True)
def serve():
    stdin,out=sys.stdin.buffer,sys.stdout.buffer
    out.write(b'RD01')
    out.flush()
    while header:=stdin.read(4):
        size=struct.unpack('<I',header)[0]
        if not 0<size<=160000:break
        data=np.frombuffer(stdin.read(4*size),dtype='<f4')
        result=decode(data).strip().encode('utf8')
        out.write(struct.pack('<I',len(result))+result)
        out.flush()
if __name__=='__main__': serve()
