"""converti.py <repo HF> <uscita.gguf> [--mmproj]: converte leggendo i pesi dalla rete un pezzo alla volta, senza tenerli su disco."""
import json, os, runpy, sys, time
L = '/w/llama'; sys.path[:0] = [L, L + '/gguf-py']
import huggingface_hub as h, requests
from gguf.utility import SafetensorRemote as S
get = requests.get; requests.get = lambda *a, **k: get(*a, **{'timeout': (20, 120), **k})  # senza, una connessione morta blocca tutto
vera, snap = S.get_data_by_range.__func__, h.snapshot_download
def riprova(cls, *a, **k):  # una caduta di rete non fa ricominciare da capo
    for n in range(8):
        try: return vera(cls, *a, **k)
        except requests.RequestException as e: print('rete:', type(e).__name__, flush=True); time.sleep(5 * 2 ** n)
    raise SystemExit('rete assente')
S.get_data_by_range = classmethod(riprova)
def scarica(*a, **k):
    d = snap(*a, **k); f = d + '/preprocessor_config.json'
    if 'ArtiMuse' in k['repo_id'] and not os.path.exists(f):  # manca nel deposito: valori da src/eval/eval_image.py degli autori
        json.dump({'image_mean': [.485, .456, .406], 'image_std': [.229, .224, .225], 'size': 448, 'crop_size': 448}, open(f, 'w'))
    return d
h.snapshot_download = scarica
repo, uscita, *altro = sys.argv[1:]
sys.argv = ['convert_hf_to_gguf.py', repo, '--remote', '--outfile', uscita, '--outtype', 'f16' if altro else 'q8_0', *altro]
runpy.run_path(L + '/convert_hf_to_gguf.py', run_name='__main__')
