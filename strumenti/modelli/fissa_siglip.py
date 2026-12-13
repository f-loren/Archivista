# Rende fissa la forma d'ingresso della vista di SigLIP 2 (1×3×384×384) e scrive i pad della Conv al posto di auto_pad:
# senza, CoreML rifiuta il formato MLProgram («Required param 'pad' is missing») e il modello gira quasi tutto sulla CPU.
# Uso: python fissa_siglip.py <cartella con vision_model.onnx>   (serve il pacchetto onnx)
import sys
import onnx

cartella = sys.argv[1]
m = onnx.load(f'{cartella}/vision_model.onnx')
for t in m.graph.input:
    for d, v in zip(t.type.tensor_type.shape.dim, [1, 3, 384, 384]):
        d.ClearField('dim_param'); d.dim_value = v
for t in m.graph.output:
    d = t.type.tensor_type.shape.dim
    if d and not d[0].dim_value:
        d[0].ClearField('dim_param'); d[0].dim_value = 1
for n in m.graph.node:
    if n.op_type == 'Conv':
        ap = [a for a in n.attribute if a.name == 'auto_pad']
        assert all(a.s in (b'VALID', b'NOTSET') for a in ap), n.name  # solo questi equivalgono a pad zero
        for a in ap:
            n.attribute.remove(a)
        n.attribute.append(onnx.helper.make_attribute('pads', [0, 0, 0, 0]))
onnx.checker.check_model(m)
onnx.save(m, f'{cartella}/vision_model_fisso.onnx')
