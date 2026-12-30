"""python scarica.py <modello...>: scarica in /w/m, alle versioni già provate. Un modello già completo non si riscarica."""
from huggingface_hub import hf_hub_download as g
import os, shutil, sys
PRES = ('saa938/presonance-emoset-ensemble', '480e2de52a07556e1803174669e300572582419d', 'pres')  # solo pesi e configurazione: il codice degli autori non si usa
GLM = ('unsloth/GLM-4.6V-Flash-GGUF', 'c78a0727cb5ee489db2f218a212f613943023ee8', 'glm-gguf')
M = {
    'cinema': ('OZU-Technology/CinemaCLIP', '9121dccaffab7813c9db23dee13cabec75bd8587', 'cine', ['ImageEncoder.onnx', 'CinemaNetSchema.json']),
    'profondita': ('onnx-community/depth-anything-v2-small', 'main', 'depth', ['onnx/model.onnx']),
    'estetica': ('rsinema/aesthetic-scorer', '2e93f809b484701a79ecc046ae2057c9084e1d38', 'aes', ['model.pt']),
    'scorelens': ('Ray2627/ScoreLens', '797e07684909e9e00b0e1b55db56a8e7fb5dc978', 'sl', ['ScoreLens-9D/config.json', 'ScoreLens-9D/model.safetensors']),
    'emozione': ('onnx-community/siglip2-base-patch16-384-ONNX', '99f5d40afb5331b81eecee4bb02c360fbb9cdf8a', 'siglip', ['tokenizer.json', 'onnx/text_model_int8.onnx', 'onnx/vision_model.onnx']),
    'presonance1': (*PRES, ['config.json', 'weights/clipL336_e6.safetensors']),
    'presonance2': (*PRES, ['config.json', 'weights/eva02L336_e6.safetensors']),
    'presonance3': (*PRES, ['config.json', 'weights/pecoreL336_e6.safetensors']),
    'presonance4': (*PRES, ['config.json', 'weights/siglip2giant384_e6.safetensors']),
    'glm': (*GLM, ['GLM-4.6V-Flash-Q4_K_M.gguf', 'mmproj-F16.gguf']),
}
for nome in sys.argv[1:]:
    if nome not in M or os.path.exists(f'/w/m/{nome}.ok'): continue  # ResMem si scarica da solo con pip
    repo, rev, dest, files = M[nome]
    for f in files: print(g(repo, f, revision=rev, local_dir=f'/w/m/{dest}'), flush=True)
    shutil.rmtree(f'/w/m/{dest}/.cache', ignore_errors=True)
    if nome == 'glm':
        for a, b in zip(files, ('glm.gguf', 'glm-mmproj.gguf')): os.replace(f'/w/m/{dest}/{a}', f'/w/m/{b}')
        shutil.rmtree(f'/w/m/{dest}')
    else: open(f'/w/m/{nome}.ok', 'w').close()
