"""Repack Mongolian weights using the matching Whisper small GGML layout."""
import struct
import numpy as np
from safetensors import safe_open

def key(name):
    side, rest = name.split('.',1)
    if rest == 'positional_embedding':
        rest = 'embed_positions.weight'
    elif rest.startswith('ln_post.') or rest.startswith('ln.'):
        rest = 'layer_norm.' + rest.split('.')[1]
    else:
        for src,dst in [('blocks','layers'),('token_embedding','embed_tokens'),
                        ('attn_ln','self_attn_layer_norm'),('cross_attn_ln','encoder_attn_layer_norm'),
                        ('cross_attn','encoder_attn'),('attn','self_attn'),
                        ('query','q_proj'),('key','k_proj'),('value','v_proj'),('out','out_proj'),
                        ('mlp_ln','final_layer_norm'),('mlp.0','fc1'),('mlp.2','fc2')]:
            rest=rest.replace(src+'.',dst+'.') if src not in ('attn','attn_ln') else (dst+'.'+rest[len(src)+1:] if rest.startswith(src+'.') else rest.replace('.'+src+'.','.'+dst+'.'))
    return 'model.'+side+'.'+rest

with safe_open('model.safetensors',framework='numpy') as weights, open('small.bin','r+b') as f:
    def integer():
        return struct.unpack('<i',f.read(4))[0]
    assert integer()==0x67676d6c
    params=[integer() for _ in range(11)]
    print(params)
    assert params[1:5]==[1500,768,12,12]
    rows,cols=integer(),integer()
    f.seek(4*rows*cols,1)
    for _ in range(integer()):
        f.seek(integer(),1)
    used=set()
    while raw:=f.read(12):
        nd,n,kind=struct.unpack('<iii',raw)
        shape=tuple(integer() for _ in range(nd))[::-1]
        name=f.read(n).decode()
        k=key(name)
        v=weights.get_tensor(k)
        assert v.squeeze().shape==tuple(x for x in shape if x!=1),(name,v.shape,shape)
        assert kind in (0,1) and np.isfinite(v).all()
        f.write(v.astype('<f2' if kind else '<f4').tobytes())
        used.add(k)
    print('Converted tensors',len(used))
    assert len(used)>400 and set(weights.keys())-used <= {'proj_out.weight'},set(weights.keys())-used
