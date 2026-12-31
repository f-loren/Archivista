"""Prova dei modelli sulle scansioni: python prova.py <foto> <modelli> <uscita> [passo...]
Legge solo le copie in <foto>. Salva dopo ogni foto: se si interrompe, si rilancia e riprende da lì.
LIMITE (secondi) ferma il programma su una foto troppo lenta: al rilancio quella foto si salta."""
import base64, html, io, json, os, signal, subprocess, sys, time, urllib.request
from pathlib import Path
import numpy as np
from PIL import Image, ImageOps
FOTO, MOD, OUT = (Path(p).expanduser() for p in sys.argv[1:4])
OUT.mkdir(parents=True, exist_ok=True)
PAUSA, FILI = float(os.environ.get('PAUSA', '0.5')), int(os.environ.get('FILI', '4'))
FILE = sorted(p for p in FOTO.iterdir() if p.suffix.lower() in ('.jpg', '.jpeg', '.png', '.tif', '.tiff') and p.name[0] != '.')
L, PASSI = '<', ['cinema', 'profondita', 'ricordo', 'estetica', 'scorelens', 'emozione', 'presonance1', 'presonance2', 'presonance3', 'presonance4', 'glm', 'emobserver', 'emobserver_ragiona', 'artimuse', 'qrealign']
PESANTI = ('presonance4', 'glm', 'emobserver', 'emobserver_ragiona', 'artimuse', 'qrealign')  # una misura sola per foto
LIMITE, FINE = int(os.environ.get('LIMITE', '0')), float(os.environ.get('FINE', 'inf'))  # FINE: ora (epoch) oltre la quale non si comincia un'altra foto

def apri(p, lato):
    im = Image.open(p)
    if im.mode.startswith('I') or im.mode == 'F':  # TIFF a 16 bit
        a = np.asarray(im, np.float32); im = Image.fromarray((a / max(a.max(), 1) * 255).astype('uint8'))
    im = ImageOps.exif_transpose(im).convert('RGB'); im.thumbnail((lato, lato), Image.LANCZOS); return im
def tensore(im, media=0., dev=1.):
    return ((np.asarray(im, np.float32) / 255 - np.float32(media)) / np.float32(dev)).transpose(2, 0, 1)[None]
def sessione(f):
    import onnxruntime as o
    s = o.SessionOptions(); s.intra_op_num_threads = FILI; return o.InferenceSession(str(f), s, providers=['CPUExecutionProvider'])
def torch_():
    import torch; torch.set_num_threads(FILI); return torch

def cinema():
    s, sch = sessione(MOD/'cine/ImageEncoder.onnx'), json.loads((MOD/'cine/CinemaNetSchema.json').read_text())
    # lo schema elenca anche categorie che il modello non ha: si tengono le 23 della scheda
    cat = [c for c in sch['categories'] if c not in ('shot.content-rating', 'shot.set', 'shot.set-miscellaneous', 'shot.subject', 'texture')]
    eti = [(c, l) for c in cat for l in sch['categories_meta'][c]['labels']]; assert len(eti) == 101
    def f(im):
        p = s.run(['probabilities'], {'Image': tensore(im.resize((256, 256), Image.BICUBIC))})[0][0]; r = {}
        for (c, l), v in zip(eti, p): r.setdefault(c, {})[l] = float(v)
        for c, d in r.items():
            if sch['categories_meta'][c]['activation'] == 'softmax': assert abs(sum(d.values()) - 1) < .02, c  # ordine delle etichette giusto
        return r
    return f
def profondita():
    s = sessione(MOD/'depth/onnx/model.onnx')
    def f(im):
        k = 518 / min(im.size); w, h = (max(14, round(x * k / 14) * 14) for x in im.size)
        d = s.run(None, {'pixel_values': tensore(im.resize((w, h), Image.BICUBIC), [.485, .456, .406], [.229, .224, .225])})[0][0]
        a, m, b = np.percentile(d, [5, 50, 95])
        return {'scarto': float((b - a) / max(b, 1e-3)), 'grezzo': float(b - a)}
    return f
def ricordo():
    t = torch_(); from resmem import ResMem, transformer
    m = ResMem(pretrained=True).eval()
    def f(im):
        with t.no_grad(): return {'valore': m(transformer(im)[None]).item()}
    return f
def estetica():
    t = torch_(); from transformers import CLIPVisionConfig, CLIPVisionModel
    w = t.load(MOD/'aes/model.pt', map_location='cpu', weights_only=True)  # mai eseguire il codice dentro il file
    b = CLIPVisionModel(CLIPVisionConfig(patch_size=32)).eval()
    pre = 'backbone.'; sd = {k[len(pre):]: v for k, v in w.items() if k.startswith(pre)}
    if not set(sd) & set(b.state_dict()): sd = {k.replace('vision_model.', '', 1): v for k, v in sd.items()}
    r = b.load_state_dict(sd, strict=False); assert not r.missing_keys, r.missing_keys[:3]
    T = {'gusto': 'aesthetic', 'composizione': 'composition', 'luce': 'light', 'colore': 'color'}
    def f(im):
        x = ImageOps.fit(im, (224, 224), Image.BICUBIC)
        with t.no_grad(): h = b(t.from_numpy(tensore(x, [.48145466, .4578275, .40821073], [.26862954, .26130258, .27577711]))).pooler_output[0]
        return {k: float(h @ w[f'{n}_head.0.weight'][0] + w[f'{n}_head.0.bias'][0]) for k, n in T.items()}
    return f
def scorelens():
    torch_(); sys.path.insert(0, str(MOD/'ScoreLens')); from scorelens import Scorer
    s = Scorer(MOD/'sl/ScoreLens-9D', 'cpu')
    s.model.float()  # nasce in bfloat16: senza istruzioni apposta (Mac, Haswell) è 3 volte più lento o peggio, a parità di valori
    return lambda im: {k: s.score(im, d) for k, d in {'gusto': 'ava', 'complessita': 'ic9600'}.items()}
EMO = {'quiete': 'calm and peaceful', 'malinconia': 'melancholic and nostalgic', 'allegria': 'joyful and cheerful', 'solitudine': 'lonely and empty',
       'tensione': 'tense and dramatic', 'inquietudine': 'eerie and unsettling', 'tenerezza': 'tender and intimate', 'stupore': 'awe-inspiring and majestic'}
def emozione():
    from tokenizers import Tokenizer
    tk = Tokenizer.from_file(str(MOD/'siglip/tokenizer.json')); tk.enable_padding(length=64, pad_id=0); tk.enable_truncation(64)
    st = sessione(MOD/'siglip/onnx/text_model_int8.onnx'); n = lambda v: v / np.linalg.norm(v)
    q = [n(st.run(['pooler_output'], {'input_ids': np.array([tk.encode(f'a photo with a {x} mood').ids], np.int64)})[0][0]) for x in EMO.values()]
    sv = sessione(MOD/'siglip/onnx/vision_model.onnx')
    def f(im):
        v = n(sv.run(['pooler_output'], {'pixel_values': tensore(im.resize((384, 384), Image.BILINEAR), .5, .5)})[0][0])
        return {e: float(v @ x) for e, x in zip(EMO, q)}
    return f

PRES = ['divertimento', 'stupore', 'appagamento', 'entusiasmo', 'rabbia', 'disgusto', 'paura', 'tristezza']  # ordine del config.json degli autori
def presonance(i):
    def carica():
        t = torch_(); import timm; from safetensors.torch import load_file; from timm.data import create_transform
        c = json.loads((MOD/'pres/config.json').read_text()); s = c['models'][i]
        assert c['labels'] == ['amusement', 'awe', 'contentment', 'excitement', 'anger', 'disgust', 'fear', 'sadness']
        m = timm.create_model(s['architecture'], pretrained=False, num_classes=8)
        m.load_state_dict(load_file(str(MOD/'pres'/s['file']))); m.eval(); tf = create_transform(is_training=False, **s['preprocessing'])
        def f(im):  # come gli autori: media fra la foto e la foto specchiata
            x = tf(im)[None]
            with t.inference_mode(): v = sum(m(y).softmax(-1)[0] for y in (x, x.flip(3))) / 2
            return dict(zip(PRES, v.tolist()))
        return f
    return carica
presonance1, presonance2, presonance3, presonance4 = map(presonance, range(4))

# Modelli grandi: llama-server (llama.cpp) solo su questa macchina, un token per foto, si leggono le probabilità
def server(modello, proiettore, porta=18099):
    p = subprocess.Popen([str(MOD/'llama-server'), '-m', str(MOD/modello), '--mmproj', str(MOD/proiettore), '--host', '127.0.0.1', '--port', str(porta), '-t', str(FILI),
        '-c', '4096', '-np', '1', '-ngl', '0', '--no-mmproj-offload', '--cache-ram', '0', '--load-mode', 'none'], stdout=subprocess.DEVNULL, stderr=open(OUT/'server.log', 'w'))
    import atexit; atexit.register(p.terminate); server.pid = p.pid
    u = f'http://127.0.0.1:{porta}'
    def chiedi(via, corpo=None):
        q = urllib.request.Request(u + via, json.dumps(corpo).encode() if corpo else None, {'Content-Type': 'application/json'})
        return json.load(urllib.request.urlopen(q, timeout=3600))
    for _ in range(600):
        assert p.poll() is None, 'il server si è chiuso: vedi server.log'
        try: chiedi('/health'); break
        except OSError: time.sleep(1)
    segno = chiedi('/props').get('media_marker') or '<__media__>'
    def corpo(im, testo):
        b = io.BytesIO(); im.save(b, 'PNG'); return {'prompt': {'prompt_string': testo.replace('@@', segno), 'multimodal_data': [base64.b64encode(b.getvalue()).decode()]}, 'temperature': 0}
    def pensa(im, testo, tetto): return chiedi('/completion', {**corpo(im, testo), 'n_predict': tetto, 'stop': ['</think>'], 'cache_prompt': True})['content']
    def prob(im, testo, riusa=False):
        a = chiedi('/completion', {**corpo(im, testo), 'n_predict': 1, 'n_probs': 1000, 'cache_prompt': riusa})
        c = a['completion_probabilities'][0]; return {x['token']: float(np.exp(x['logprob'])) for x in c['top_logprobs']}, a['timings']
    prob.pensa = pensa; return prob
def qrealign():
    s = server('qrealign.gguf', 'qrealign-mmproj.gguf'); L5 = {' excellent': 1., ' good': .75, ' fair': .5, ' poor': .25, ' bad': 0.}
    mp = float(os.environ.get('MEGAPIXEL', '0.5')) * 1e6
    def f(im):
        k = min(1, (mp / im.width / im.height) ** .5); x = im.resize([max(32, round(v * k / 32) * 32) for v in im.size], Image.BICUBIC)
        p, _ = s(x, '<|im_start|>user\n@@How would you rate the aesthetics of this image?<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\nThe aesthetics of the image is')
        v = {k: p.get(k, 0) for k in L5}; assert sum(v.values()) > .5, v
        return {'gusto': sum(L5[k] * x for k, x in v.items()) / sum(v.values()), 'massa': sum(v.values())}
    return f
def artimuse():
    s = server('artimuse.gguf', 'artimuse-mmproj.gguf')
    A = [('a' if n < 26 else 'c' if n < 51 else 'd' if n < 76 else 'e') + chr(97 + (n if n < 26 else (n - 1) % 25)) for n in range(101)]
    D = """
        Rate the aesthetics score of the image in 0-100. 
        In the output format, numbers are replaced by 2 corresponding letters, 
        and the mapping relationship is: 
        score 0 to 25: 0-aa, 1-ab, 2-ac, 3-ad, ... , 25-az,
        score 26 to 50: 26-ca, 27-cb, 28-cc, 29-cd, ..., 50-cy,
        score 51 to 75: 51-da, 52-db, 53-dc, 54-dd, ..., 75-dy,
        score 76 to 100: 76-ea, 77-eb, 78-ec, 79-ed, ..., 100-ey.

        The answer only outputs 2 corresponding letters.
        """
    SYS = '你是书生·万象，英文名是InternVL，是由上海人工智能实验室、清华大学及多家合作单位联合开发的多模态大语言模型。'
    def f(im):
        p, _ = s(im.resize((448, 448), Image.BICUBIC), f'<|im_start|>system\n{SYS}<|im_end|>\n<|im_start|>user\n@@\n{D}<|im_end|>\n<|im_start|>assistant\n')
        v = np.array([p.get(a, 0.) for a in A]); assert v.sum() > .5, v.sum()
        return {'gusto': float(v @ np.arange(101) / v.sum()), 'massa': float(v.sum())}
    return f

PROVA = {'quiete': 'calm and peace', 'malinconia': 'melancholy and nostalgia', 'allegria': 'joy and cheerfulness', 'solitudine': 'loneliness and emptiness',
         'tensione': 'tension', 'inquietudine': 'unease', 'tenerezza': 'tenderness', 'stupore': 'awe and wonder'}
def frasi(nome, inizio, fine, apre='<answer>', ragiona=0):
    s = server(f'{nome}.gguf', f'{nome}-mmproj.gguf'); mp = float(os.environ.get('MEGAPIXEL', '0.5')) * 1e6
    def f(im):  # una frase per emozione, nella forma con cui EmObserver e' stato allenato; il valore e' quanto pesa «Correct» su «Incorrect» (logaritmo)
        k = min(1, (mp / im.width / im.height) ** .5); x = im.resize([max(32, round(v * k / 32) * 32) for v in im.size], Image.BICUBIC); r, massa, pensieri = {}, [], {}
        for e, w in PROVA.items():
            t = (f"{inizio}@@Is the following statement correct about the image? Upon viewing this image, observers, despite various individual or contextual factors, are most likely to experience {w}. {fine}")
            if ragiona: pensieri[e] = s.pensa(x, t, ragiona).strip(); t += pensieri[e] + '\n</think>'
            p, _ = s(x, t + apre, True)
            si, no = p.get('Correct', 0), p.get('Incorrect', 0) + p.get('In', 0); massa.append(si + no); r[e] = float(np.log(max(si, 1e-9) / max(no, 1e-9)))
        assert min(massa) > .3, massa
        return {**r, 'massa': min(massa), **({'pensieri': pensieri} if ragiona else {})}
    return f
EMOB = '<|im_start|>user\n', "Choose the answer from {'A': 'Correct.', 'B': 'Incorrect.'}." ' Answer in the format of <think>...</think><answer>...</answer>.<|im_end|>\n<|im_start|>assistant\n<think>\n'
def emobserver(): return frasi('emobserver', EMOB[0], EMOB[1] + '\n</think>')  # risposta diretta, veloce
def emobserver_ragiona(): return frasi('emobserver', *EMOB, ragiona=int(os.environ.get('PENSIERO', '400')))  # come e' stato allenato: prima ragiona, poi risponde
def glm(): return frasi('glm', '[gMASK]<sop><|user|>\n', 'Answer with one word, Correct or Incorrect.<|assistant|>\n<think></think>\n', '<|begin_of_box|>')  # il suo formato: la risposta in un riquadro

def esegui(nome):
    dest = OUT/f'{nome}.json'
    if dest.exists(): return print(nome, 'già fatto')
    par = OUT/f'{nome}.parziale.json'; st = json.loads(par.read_text()) if par.exists() else {'foto': {}, 't': []}; r, t = st['foto'], st['t']
    def salva(): par.with_suffix('.tmp').write_text(json.dumps(st)); par.with_suffix('.tmp').replace(par)
    if sum(v is None for v in r.values()) >= 3: sys.exit(f'{nome}: tre foto oltre il limite, modello abbandonato')
    if hasattr(signal, 'SIGALRM'): signal.signal(signal.SIGALRM, signal.SIG_DFL)  # chiude il programma anche a metà di un calcolo
    t0 = time.time(); f = globals()[nome](); carico = time.time() - t0
    for p in FILE:
        if p.name in r: continue
        if time.time() > FINE: print(nome, 'sospeso, fatte', len(r), 'foto su', len(FILE)); sys.exit(75)
        r[p.name] = None; salva()
        def ferma(*_): r.pop(p.name, None); salva(); os._exit(75)  # fine orario o docker stop: la foto in corso si rifà, non conta come saltata
        signal.signal(signal.SIGTERM, ferma)
        if LIMITE: signal.alarm(LIMITE)
        try:
            im = apri(p, 1600); t0 = time.time(); a = f(im); t.append(time.time() - t0)
            # seconda misura, a metà grandezza: il valore è stabile? Non per i modelli grandi, costa troppo
            r[p.name] = [a, a if nome in PESANTI else f(im.resize((max(1, im.width // 2), max(1, im.height // 2)), Image.LANCZOS))]
        except OSError as e: r.pop(p.name); print('saltata', p.name, e)
        signal.alarm(0); signal.signal(signal.SIGTERM, signal.SIG_DFL); salva(); time.sleep(PAUSA)
    r = {k: v for k, v in r.items() if v}; import resource
    mem = (resource.getrusage(resource.RUSAGE_SELF).ru_maxrss) / (1e9 if sys.platform == 'darwin' else 1e6)
    if hasattr(server, 'pid'):  # modelli grandi: conta la memoria del server
        mem = next(int(x.split()[1]) for x in open(f'/proc/{server.pid}/status') if x.startswith('VmHWM')) / 1e6
    dest.write_text(json.dumps({'foto': r, 'secondi': float(np.median(t)), 'carico': carico, 'memoria_gb': mem}))
    print(nome, len(r), 'foto', f'{np.median(t):.2f} s a foto, {mem:.1f} GB')

IT = {'extreme-wide': 'campo lunghissimo', 'wide': 'campo lungo', 'full': 'figura intera', 'medium-wide': 'campo medio', 'medium': 'mezza figura', 'medium-closeup': 'mezzo primo piano', 'closeup': 'primo piano',
 'aerial': 'dall\'aria', 'elevated': 'da posizione elevata', 'above-subject': 'sopra il soggetto', 'eye-level': 'altezza occhi', 'below-subject': 'sotto il soggetto', 'ground-level': 'altezza terra',
 'balanced': 'equilibrata', 'center': 'al centro', 'left': 'a sinistra', 'right': 'a destra', 'soft': 'morbida', 'neutral': 'intermedia', 'hard': 'dura', 'low': 'basso', 'high': 'alto', 'na': 'non definita',
 'ambient': 'diffusa', 'back': 'controluce', 'front': 'frontale', 'top': 'dall\'alto', 'under': 'dal basso', 'blackwhite': 'bianco e nero', 'cool': 'fredda', 'warm': 'calda', 'mixed': 'mista',
 'analagous': 'colori vicini', 'complementary': 'colori opposti', 'monochrome': 'un colore solo', 'desaturated': 'poco saturi', 'saturated': 'saturi'}
def rango(v): return np.argsort(np.argsort(v))
def foglio():
    def mini(n):
        b = io.BytesIO(); im = apri(FOTO/n, 320); im.save(b, 'JPEG', quality=72); return 'data' + ':image/jpeg;base64,' + base64.b64encode(b.getvalue()).decode()
    usate, sez = {}, []
    def fila(t, nn):
        o = f'<h3>{html.escape(t)}</h3><div class="f">'
        for n, v in nn: usate.setdefault(n, len(usate)); o += f'<figure>{L}img data-i="{usate[n]}" alt="{html.escape(n)}"><figcaption>{html.escape(v)}</figcaption></figure>'
        return o + '</div>'
    def scrivi(file, titolo, intro):
        img = json.dumps([mini(n) for n in usate])
        (OUT/file).write_text(f'''<!DOCTYPE html><html lang="it"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{titolo}</title>{L}style>
body{{font:16px/1.4 system-ui,sans-serif;margin:0 auto;max-width:1200px;padding:20px;color:#1c1b19;background:#f7f5f0}}h1{{font-size:26px}}h2{{font-size:21px;margin:0}}h3{{font-size:16px;font-weight:500;margin:14px 0 6px}}p{{margin:2px 0;color:#5d5a53}}section{{border-top:1px solid #d8d4ca;padding:20px 0}}
.f{{display:flex;gap:8px;overflow-x:auto}}figure{{margin:0;flex:none}}img{{height:130px;display:block;border-radius:4px}}figcaption{{font-size:14px;color:#5d5a53}}.n{{color:#1c1b19;font-weight:600}}</style>
<h1>{titolo} su {len(FILE)} scansioni</h1><p>{intro}</p>{''.join(sez)}
{L}script>const I={img};document.querySelectorAll('img[data-i]').forEach(e=>e.src=I[e.dataset.i])</script></html>''')
    return fila, sez, scrivi
COPPIE = {'quiete': 'appagamento', 'malinconia': 'tristezza', 'allegria': 'divertimento', 'inquietudine': 'paura', 'stupore': 'stupore'}  # le più vicine fra le otto fisse di Presonance
def emozioni(d):
    """emozioni.html: per ogni emozione, una riga per modello con le 8 foto che la portano di più. Ritorna gli accordi fra i modelli."""
    M = {t: {n: x[0] for n, x in d[p]['foto'].items()} for p, t in [('emozione', 'SigLIP 2, il metodo di oggi'), ('emobserver', 'EmObserver 8B, risposta diretta'), ('emobserver_ragiona', 'EmObserver 8B, dopo aver ragionato'), ('glm', 'GLM-4.6V-Flash 9B')] if p in d}
    # dopo il ragionamento la risposta e' un si' o un no quasi certo, senza sfumature: prima le foto col si', nell'ordine della risposta diretta
    a, b = 'EmObserver 8B, risposta diretta', 'EmObserver 8B, dopo aver ragionato'
    if b in M: M[b] = {n: {e: M[a][n][e] + 100 * (x[e] > 0) for e in EMO} for n, x in M[b].items() if n in M.get(a, {})}
    q = [d[p]['foto'] for p in PASSI if p.startswith('presonance') and p in d]
    if q: P = {n: {e: float(np.mean([x[n][0][e] for x in q])) for e in PRES} for n in q[0] if all(n in x for x in q)}
    if not M and not q: return {}
    fila, sez, scrivi = foglio(); acc = {}
    def riga(t, v):
        if t == b: t += f': sì a {sum(x > 50 for x in v.values())} foto su {len(v)}'
        return fila(t, [(n, str(i + 1)) for i, n in enumerate(sorted(v, key=v.get, reverse=True)[:8])])
    for e in EMO:
        V = {t: {n: x[e] for n, x in F.items()} for t, F in M.items()}
        if q and e in COPPIE: V[f'Presonance, «{COPPIE[e]}»'] = {n: x[COPPIE[e]] for n, x in P.items()}
        sez.append(f'<section><h2>{e.capitalize()}</h2>' + ''.join(riga(t, v) for t, v in V.items()) + '</section>'); T = list(V)
        for i, a in enumerate(T):
            for b in T[i + 1:]:
                nn = sorted(V[a].keys() & V[b].keys())
                if len(nn) > 2: acc.setdefault(e, {})[f'{a} / {b}'] = round(float(np.corrcoef(rango([V[a][n] for n in nn]), rango([V[b][n] for n in nn]))[0, 1]), 2)
    if q:
        for e in [x for x in PRES if x not in COPPIE.values()]: sez.append(f'<section><h2>{e.capitalize()}</h2>' + riga('Presonance', {n: x[e] for n, x in P.items()}) + '</section>')
    scrivi('emozioni.html', 'Prova delle emozioni', 'Per ogni emozione, le 8 foto che secondo ciascun modello la portano di più, dalla prima all\'ottava. Se un modello ne ha riconosciute meno, le ultime della fila contano poco.')
    return acc
def pagina():
    d = {p: json.loads((OUT/f'{p}.json').read_text()) for p in PASSI if (OUT/f'{p}.json').exists()}
    fila, sez, scrivi = foglio(); num = 0
    riass = []
    def scala(tit, passo, k, basso, alto, mod):
        nonlocal num
        if passo not in d: return
        num += 1; F = d[passo]['foto']; nn = list(F); a, b = (np.array([F[n][i][k] for n in nn]) for i in (0, 1)); ra = rango(a)
        rho = float(np.corrcoef(ra, rango(b))[0, 1]); o = np.argsort(a); m = min(10, len(nn) // 2)
        riass.append([f'{num}. {tit}', mod, rho, float(a.min()), float(a.max())]); pos = lambda i: str(round(100 * ra[i] / max(len(nn) - 1, 1)))
        nota = '' if rho >= .8 else '<p class="n">Valore instabile: cambia molto con la misura della foto</p>'
        sez.append(f'<section><h2>{num}. {tit}</h2><p>{mod}</p>{nota}' + fila('Le più ' + alto, [(nn[i], pos(i)) for i in o[::-1][:m]]) + fila('Le più ' + basso, [(nn[i], pos(i)) for i in o[:m]]) + '</section>')
    def parole(tit, passo, quali, mod):
        nonlocal num
        if passo not in d: return
        num += 1; F = d[passo]['foto']; corpo, ug = '', []
        for sotto, scegli in quali:
            g = {}
            for n, (a, b) in F.items():
                (e, v), (e2, _) = scegli(a), scegli(b); ug.append(e == e2); g.setdefault(e, []).append((v, n))
            for e, x in sorted(g.items(), key=lambda y: -len(y[1])):
                if e != 'na': corpo += fila(f'{sotto}{IT.get(e, "primissimo piano" if e.startswith("extreme-closeup") else e)}, {len(x)} foto', [(n, '') for _, n in sorted(x, reverse=True)[:6]])
        riass.append([f'{num}. {tit}', mod, float(np.mean(ug)), None, None]); sez.append(f'<section><h2>{num}. {tit}</h2><p>{mod}</p>{corpo}</section>')
    cat = lambda c: (lambda a: max(a[c].items(), key=lambda x: x[1]))
    scala('Ricordabilità', 'ricordo', 'valore', 'dimenticabili', 'ricordabili', 'ResMem')
    scala('Profondità', 'profondita', 'grezzo', 'piatte', 'profonde', 'Depth Anything V2 Small')
    scala('Complessità', 'scorelens', 'complessita', 'semplici', 'ricche', 'ScoreLens-9D')
    scala('Gusto medio, primo modello', 'scorelens', 'gusto', 'basse', 'alte', 'ScoreLens-9D')
    scala('Gusto medio, secondo modello', 'estetica', 'gusto', 'basse', 'alte', 'aesthetic-scorer')
    scala('Composizione', 'estetica', 'composizione', 'basse', 'alte', 'aesthetic-scorer')
    scala('Gusto medio, terzo modello (grande)', 'qrealign', 'gusto', 'basse', 'alte', 'Q-ReAlign Pro 9B')
    scala('Gusto medio, quarto modello (grande, addestrato su foto d\'arte)', 'artimuse', 'gusto', 'basse', 'alte', 'ArtiMuse 8B')
    parole('Inquadratura', 'cinema', [('Campo: ', cat('shot.framing')), ('Altezza: ', cat('shot.height')), ('Soggetto: ', cat('shot.composition'))], 'CinemaCLIP')
    parole('Luce', 'cinema', [('Luce: ', cat('shot.lighting.cast')), ('Contrasto: ', cat('shot.lighting.contrast')), ('Direzione: ', cat('shot.lighting.direction'))], 'CinemaCLIP')
    parole('Colore', 'cinema', [('Tonalità: ', cat('color.tones')), ('Rapporto: ', cat('color.theory')), ('Saturazione: ', cat('color.saturation'))], 'CinemaCLIP')
    if 'emozione' in d:  # ogni emozione rispetto alla sua media: le frasi non partono alla pari
        F = d['emozione']['foto']; M = {e: (np.mean([x[0][e] for x in F.values()]), np.std([x[0][e] for x in F.values()]) + 1e-9) for e in EMO}
        parole('Emozione', 'emozione', [('', lambda a: max(((e, (a[e] - M[e][0]) / M[e][1]) for e in EMO), key=lambda x: x[1]))], 'SigLIP 2, già nell\'app')
    scrivi('prova.html', 'Prova dei modelli', 'Sotto le foto delle scale c\'è il posto nella prova, da 0 a 100. Nelle voci a parole ci sono fino a 6 esempi per parola.')
    acc = emozioni(d)
    print(json.dumps({'voci [nome, modello, stabilita, min, max]': riass, 'accordo fra modelli sulle emozioni (posti in classifica, da -1 a 1)': acc, 'tempi': {p: [round(x['secondi'], 2), round(x['memoria_gb'], 1)] for p, x in d.items()}}, ensure_ascii=False, indent=1))

if __name__ == '__main__':
    assert FILE, 'nessuna foto'
    for p in sys.argv[4:]: pagina() if p == 'pagina' else esegui(p)
