"""converti.py <repo HF> <uscita.gguf> [--mmproj]: con abbastanza disco scarica i pesi in tmp/pesi e poi converte;
se il disco non basta legge i pesi dalla rete un pezzo alla volta, senza salvarli: più lento, e Hugging Face può rallentare le molte richieste."""
import json, os, runpy, shutil, sys, time
L = '/w/llama'; sys.path[:0] = [L, L + '/gguf-py']
import huggingface_hub as h, requests
from gguf.utility import SafetensorRemote as S
snap, B, blocchi = h.snapshot_download, 256 * 2**20, {}
def scarica_pezzo(url, da, a):  # riprende da dove era arrivato se la rete cade o si pianta (meno di 4 MB in 15 secondi)
    d, prove = bytearray(), 0
    while len(d) < a - da:
        prima = len(d)
        try:
            with requests.get(url, headers={**S._get_request_headers(), 'Range': f'bytes={da + len(d)}-{a - 1}'}, stream=True, timeout=(15, 15)) as r:
                if r.status_code == 416: break
                r.raise_for_status(); assert r.status_code == 206, 'il server non accetta le letture a pezzi'
                totale, t, n = int(r.headers['Content-Range'].split('/')[1]), time.time(), len(d)
                for x in r.iter_content(2**14):
                    d += x
                    if len(d) - n > 2**22: t, n = time.time(), len(d)
                    elif time.time() - t > 15: raise requests.Timeout
            a = min(a, totale)
        except requests.RequestException as e:
            prove = 0 if len(d) > prima else prove + 1; print('rete:', type(e).__name__, flush=True)
            if prove > 7: raise SystemExit('rete assente')
            time.sleep(2 * 2 ** prove)
    return bytes(d)
def blocco(url, n):  # i file si leggono a blocchi di 256 MB: chiedere ogni pezzetto da solo è lentissimo
    if (url, n) not in blocchi:
        while len(blocchi) > 3: blocchi.pop(next(iter(blocchi)))
        blocchi[url, n] = scarica_pezzo(url, n * B, (n + 1) * B)
    return blocchi[url, n]
def leggi(cls, url, start, size=-1):
    if size < 0: r = requests.get(url, headers=cls._get_request_headers(), timeout=60); r.raise_for_status(); return r.content[start:]
    fine = start + size; return b''.join(blocco(url, n)[max(0, start - n * B):fine - n * B] for n in range(start // B, (fine - 1) // B + 1))
S.get_data_by_range = classmethod(leggi)
def scarica_preproc(d):
    f = d + '/preprocessor_config.json'
    if 'ArtiMuse' in repo and not os.path.exists(f):  # manca nel deposito: valori da src/eval/eval_image.py degli autori
        json.dump({'image_mean': [.485, .456, .406], 'image_std': [.229, .224, .225], 'size': 448, 'crop_size': 448}, open(f, 'w'))
def scarica(*a, **k): d = snap(*a, **k); scarica_preproc(d); return d
h.snapshot_download = scarica
repo, uscita, *altro = sys.argv[1:]
pesi = '/w/tmp/pesi/' + repo.split('/')[1]
if not os.path.exists(pesi + '/.completo'):
    G = sum(f.size or 0 for f in h.HfApi().model_info(repo, files_metadata=True).siblings if f.rfilename.endswith('.safetensors')) / 1e9
    if shutil.disk_usage('/w').free / 1e9 > G * 1.55 + float(os.environ.get('LIBERI', '10')):  # pesi, più la prima versione convertita a 8 bit
        print(f'scarico {G:.1f} GB in {pesi}', flush=True); snap(repo, local_dir=pesi, allow_patterns=['*.safetensors', '*.json', '*.txt', '*.jinja', '*.model', '*.py'], max_workers=2); open(pesi + '/.completo', 'w').close()
fonte = [pesi] if os.path.exists(pesi + '/.completo') else [repo, '--remote']
if fonte == [pesi]: scarica_preproc(pesi)
sys.argv = ['convert_hf_to_gguf.py', *fonte, '--outfile', uscita, '--outtype', 'f16' if altro else 'q8_0', *altro]
runpy.run_path(L + '/convert_hf_to_gguf.py', run_name='__main__')
