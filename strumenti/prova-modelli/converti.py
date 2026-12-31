"""converti.py <repo HF> <uscita.gguf> [--mmproj]: scarica e converte tenendo sul disco un solo file dei pesi per volta."""
import json, os, runpy, sys, time
L = '/w/llama'; sys.path[:0] = [L, L + '/gguf-py']
import huggingface_hub as h, requests
from gguf.utility import SafetensorRemote as S
snap, PESI = h.snapshot_download, '/w/tmp/pesi'; os.makedirs(PESI, exist_ok=True)
def scarica_file(url, f):  # riprende da dove era arrivato se la rete cade o si pianta (meno di 4 MB in 15 secondi)
    prove, totale = 0, None
    while totale is None or os.path.getsize(f) < totale:
        prima = os.path.getsize(f) if os.path.exists(f) else 0
        try:
            with open(f, 'ab') as o, requests.get(url, headers={**S._get_request_headers(), 'Range': f'bytes={prima}-'}, stream=True, timeout=(15, 15)) as r:
                if r.status_code == 416: return  # era già completo
                r.raise_for_status(); assert r.status_code == 206, 'il server non accetta le letture a pezzi'
                totale, t, n = int(r.headers['Content-Range'].split('/')[1]), time.time(), 0
                for x in r.iter_content(2**16):
                    o.write(x); n += len(x)
                    if n > 2**22: t, n = time.time(), 0
                    elif time.time() - t > 15: raise requests.Timeout
        except requests.RequestException as e:
            prove = 0 if os.path.getsize(f) > prima else prove + 1; print('rete:', type(e).__name__, flush=True)
            if prove > 7: raise SystemExit('rete assente')
            time.sleep(2 * 2 ** prove)
def leggi(cls, url, start, size=-1):  # i pesi si leggono in ordine: sul disco sta un solo file per volta (5 GB), poi si cancella
    f = f"{PESI}/{url.split('/')[-1]}"
    if size < 0 or start == 0 and not os.path.exists(f + '.ok'):  # indici e intestazioni, pochi MB
        for t in range(8):
            try: r = requests.get(url, headers={**cls._get_request_headers(), **({'Range': f'bytes=0-{size - 1}'} if size > 0 else {})}, timeout=60); r.raise_for_status(); return r.content[start:]
            except requests.RequestException as e: print('rete:', type(e).__name__, flush=True); time.sleep(5 * 2 ** t)
        raise SystemExit('rete assente')
    if not os.path.exists(f + '.ok'):
        for g in os.listdir(PESI):
            if g.split('.ok')[0] != f.split('/')[-1]: os.remove(f'{PESI}/{g}')
        print('scarico', f.split('/')[-1], flush=True); scarica_file(url, f); open(f + '.ok', 'w').close()
    with open(f, 'rb') as o: o.seek(start); return o.read(size)
S.get_data_by_range = classmethod(leggi)
def scarica(*a, **k):
    d = snap(*a, **k); f = d + '/preprocessor_config.json'
    if 'ArtiMuse' in k['repo_id'] and not os.path.exists(f):  # manca nel deposito: valori da src/eval/eval_image.py degli autori
        json.dump({'image_mean': [.485, .456, .406], 'image_std': [.229, .224, .225], 'size': 448, 'crop_size': 448}, open(f, 'w'))
    return d
h.snapshot_download = scarica
repo, uscita, *altro = sys.argv[1:]
sys.argv = ['convert_hf_to_gguf.py', repo, '--remote', '--outfile', uscita, '--outtype', 'f16' if altro else 'q8_0', *altro]
runpy.run_path(L + '/convert_hf_to_gguf.py', run_name='__main__')
