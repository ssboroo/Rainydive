from torch.onnx import register_custom_op_symbolic,symbolic_helper
@symbolic_helper.parse_args("v","i")
def concat(g,items,dim):
    return g.op("Concat",*symbolic_helper._unpack_list(items),axis_i=dim)
register_custom_op_symbolic("aten::cat",concat,17)
import torch
from transformers import MoonshineForConditionalGeneration
from onnxruntime.quantization import quantize_dynamic, QuantType
import onnxruntime as ort
import numpy as np

m=MoonshineForConditionalGeneration.from_pretrained('moon',attn_implementation='eager').eval()
m.config.use_cache=False
class Encoder(torch.nn.Module):
    def __init__(self):
        super().__init__()
        self.enc=m.model.encoder
    def forward(self,x):
        return self.enc(input_values=x,return_dict=False)[0]
class Decoder(torch.nn.Module):
    def __init__(self):
        super().__init__()
        self.dec=m.model.decoder
        self.proj=m.get_output_embeddings()
    def forward(self,tokens,memory):
        y=self.dec(input_ids=tokens,encoder_hidden_states=memory,use_cache=False,return_dict=False)[0]
        return self.proj(y[:,-1,:])
def export(name,model,args,names,axes):
    model.eval()
    torch.onnx.export(model,args,name+'.onnx',input_names=names,output_names=['out'],dynamic_axes=axes,opset_version=17)
    quantize_dynamic(name+'.onnx','moon/'+name+'.onnx',weight_type=QuantType.QInt8,op_types_to_quantize=['MatMul','Gemm'])
with torch.no_grad():
    x=torch.randn(1,32000)
    enc,dec=Encoder(),Decoder()
    memory=enc(x)
    export('enc',enc,(x,),['audio'],{'audio':{1:'samples'},'out':{1:'steps'}})
    export('dec',dec,(torch.tensor([[1,3,4]]),memory),['ids','memory'],{'ids':{1:'length'},'memory':{1:'steps'}})
    aa=ort.InferenceSession('moon/enc.onnx')
    dd=ort.InferenceSession('moon/dec.onnx')
    for n in [24000,48000]:
        y=aa.run(None,{'audio':np.zeros((1,n),np.float32)})[0]
        for k in [1,2,8]:
            z=dd.run(None,{'ids':np.ones((1,k),np.int64),'memory':y})[0]
            assert z.shape==(1,2003) and np.isfinite(z).all()
