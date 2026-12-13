#!/usr/bin/env python3
"""Costruisce dizionario.json dalle liste a mano (sorgenti/*.txt) e lo controlla.

Uso: python3 costruisci.py <cartella sorgenti> <vision-classi.txt> <uscita.json> [revisione.md]
Riga delle liste: classe|it|padre|opzioni
  classe  = identificatore di Vision, oppure +id per una voce che Vision non ha
  it      = parola italiana, oppure =id per accorpare la classe a un'altra voce
  opzioni = en=..;sin=a,b;sinen=a,b;frase=..;nascosta   (frase=- : nessuna regola siglip;
            nascosta: segnale interno, non si scrive nei sidecar né si cerca)
"""
import json, re, sys, glob, os, datetime

src_dir, classi_path, out_path = sys.argv[1:4]
rev_path = sys.argv[4] if len(sys.argv) > 4 else None

classi = [l.strip() for l in open(classi_path, encoding='utf-8') if l.strip()]
errori, avvisi = [], []

voci, ordine, accorpate = {}, [], {}
for path in sorted(glob.glob(os.path.join(src_dir, '*.txt'))):
    for n, riga in enumerate(open(path, encoding='utf-8'), 1):
        riga = riga.rstrip('\n')
        if not riga.strip() or riga.startswith('#'):
            continue
        parti = riga.split('|')
        if len(parti) != 4:
            errori.append(f'{os.path.basename(path)}:{n}: servono 4 campi: {riga}')
            continue
        classe, it, padre, opz = (p.strip() for p in parti)
        if it.startswith('='):
            accorpate[classe] = it[1:]
            continue
        vid = classe[1:] if classe.startswith('+') else classe
        if vid in voci:
            errori.append(f'{os.path.basename(path)}:{n}: voce doppia {vid}')
            continue
        o = {}
        for kv in filter(None, (x.strip() for x in opz.split(';'))):
            k, _, v = kv.partition('=')
            o[k.strip()] = v.strip()
        voci[vid] = dict(id=vid, it=it, padre=padre or None, opz=o,
                         vision=[] if classe.startswith('+') else [classe])
        ordine.append(vid)

for c, dest in accorpate.items():
    if dest not in voci:
        errori.append(f'accorpata {c} -> {dest}: la voce non esiste')
    else:
        voci[dest]['vision'].append(c)

# copertura delle classi di Vision
usate = {}
for v in voci.values():
    for c in v['vision']:
        usate.setdefault(c, []).append(v['id'])
for c in classi:
    if c not in usate:
        errori.append(f'classe di Vision senza voce: {c}')
    elif len(usate[c]) > 1:
        errori.append(f'classe {c} in più voci: {usate[c]}')
for c in usate:
    if c not in classi:
        errori.append(f'classe che Vision non ha: {c}')

# famiglie
for v in voci.values():
    if v['padre'] and v['padre'] not in voci:
        errori.append(f'{v["id"]}: padre {v["padre"]} non esiste')
def catena(vid):
    vista, out = set(), []
    while vid:
        if vid in vista:
            errori.append(f'ciclo nella famiglia di {vid}')
            break
        vista.add(vid); out.append(vid)
        vid = voci[vid]['padre'] if vid in voci else None
    return list(reversed(out))
for v in voci.values():
    v['catena'] = catena(v['id'])
    if len(v['catena']) > 5:
        avvisi.append(f'{v["id"]}: famiglia di {len(v["catena"])} livelli')

# parole e sinonimi
MASSA = set('''food fruit meat seafood bread cheese butter honey rice pasta spaghetti sushi soup water ice snow sand grass moss
fog wine beer coffee tea juice chocolate caramel popcorn quinoa hummus guacamole bacon ham salami beef pepperoni curry
oatmeal cereal granola jelly jello pudding coleslaw sauerkraut paella risotto tempura teriyaki falafel tabbouleh lava fire
wood glass architecture nature clothing furniture art music sport recreation weather light money media material
seaweed garlic dill cilantro rosemary lemongrass turmeric wasabi mustard sesame chives quinoa yogurt edamame naan
green beans fries nachos spare ribs dumplings tapas spices herbs nuts sugar cube pickles roe corn broccoli spinach
lettuce celery arugula cauliflower asparagus taro daikon kohlrabi rhubarb radish leek eggplant zucchini lava fog'''.split())
def frase_di(v):
    f = v['opz'].get('frase')
    if f == '-':
        return None
    if f:
        return f
    en = v['en']
    if en in MASSA or en.endswith('ing') or (en.endswith('s') and not en.endswith('ss')):
        return f'a photo of {en}'
    art = 'an' if en[0] in 'aeiou' else 'a'
    return f'a photo of {art} {en}'

for v in voci.values():
    v['en'] = v['opz'].get('en') or v['id'].replace('_', ' ')
    v['sin_it'] = [s.strip() for s in v['opz'].get('sin', '').split(',') if s.strip()]
    v['sin_en'] = [s.strip() for s in v['opz'].get('sinen', '').split(',') if s.strip()]
    v['frase'] = frase_di(v)

for lingua, campo, sin in (('it', 'it', 'sin_it'), ('en', 'en', 'sin_en')):
    chi = {}
    for v in voci.values():
        for p in [v[campo]] + v[sin]:
            chi.setdefault(p.lower(), []).append(v['id'])
        for p in [v[campo]] + v[sin]:
            if '|' in p or ',' in p:
                errori.append(f'{v["id"]}: «{p}» contiene | o virgola')
            if p != p.strip():
                errori.append(f'{v["id"]}: spazi in «{p}»')
    for p, ids in chi.items():
        u = sorted(set(ids))
        if len(u) > 1:
            (errori if lingua == 'it' else avvisi).append(f'[{lingua}] «{p}» in più voci: {u}')
        elif len(ids) > 1:
            avvisi.append(f'[{lingua}] «{p}» ripetuta in {u[0]}')

for v in voci.values():
    if v['it'] != v['it'].lower() and v['it'] not in ('dj',):
        avvisi.append(f'{v["id"]}: maiuscole in «{v["it"]}»')
    if v['frase'] and len(v['frase'].split()) > 40:
        errori.append(f'{v["id"]}: frase siglip troppo lunga')

# regole speciali (non dalla lista)
SPECIALI = {
    'black_and_white': [{'tipo': 'pixel', 'misura': 'saturazione', 'max': 12}],
    'portrait': [{'tipo': 'volti', 'min': 1, 'area_min': 0.08}],
    'group': [{'tipo': 'persone', 'min': 3}],
    'people': [{'tipo': 'persone', 'min': 1}],
    'crowd': [{'tipo': 'persone', 'min': 15}],
    'blurry': [{'tipo': 'pixel', 'misura': 'nitidezza', 'max': None}],
    'overexposed': [{'tipo': 'pixel', 'misura': 'esposizione', 'min': None}],
    'underexposed': [{'tipo': 'pixel', 'misura': 'esposizione', 'max': None}],
    'film_grain': [{'tipo': 'pixel', 'misura': 'grana', 'min': None}],
    # secondi segnali del server (prova v3 sui 230 provini D100, 9/12; il Mac li salta)
    'interior_room': [{'tipo': 'scena', 'modello': 'places365', 'interno_min': 0.82}],
    'tree': [{'tipo': 'oggetti', 'modello': 'oiv7', 'classi': ['Tree', 'Palm tree', 'Maple', 'Willow', 'Christmas tree'], 'min': 0.11}],
    'flower': [{'tipo': 'oggetti', 'modello': 'oiv7', 'classi': ['Flower', 'Rose', 'Lily', 'Sunflower'], 'min': 0.115}],
    'utility': [{'tipo': 'vision', 'servizio': True},
                {'tipo': 'vision', 'classi': ['screenshot', 'document', 'receipt', 'printed_page', 'whiteboard']}],
}
for k in SPECIALI:
    if k not in voci:
        errori.append(f'regola speciale per voce che non c\'è: {k}')

def regole(v):
    r = []
    if v['vision']:
        r.append({'tipo': 'vision', 'classi': v['vision']})
    r += SPECIALI.get(v['id'], [])
    if v['frase']:
        r.append({'tipo': 'siglip', 'frase': v['frase']})
    return r

# ordine: albero, figli in ordine alfabetico italiano
figli = {}
for vid in ordine:
    figli.setdefault(voci[vid]['padre'], []).append(vid)
for k in figli:
    figli[k].sort(key=lambda i: voci[i]['it'])
sequenza = []
def visita(p, d):
    for i in figli.get(p, []):
        sequenza.append((i, d)); visita(i, d + 1)
visita(None, 0)

uscita = {
    'formato': 'archivista-dizionario',
    'versione_schema': 1,
    'versione': datetime.date.today().isoformat(),
    'stato': 'prima stesura di Claude, rivista con l\'autore il 9/12/2026 (SPEC §6 bis, D101)',
    'lingue': ['it', 'en'],
    'fonti': {'vision': {'richiesta': 'VNClassifyImageRequest', 'revisioni': [1, 2], 'classi': len(classi),
                         'letto_su': 'macOS 27.0.1, Mac mini M2 Pro, 9/12/2026'}},
    'campi': {
        'id': 'chiave stabile, in inglese: non cambia se cambia la parola',
        'it': 'parola italiana, scritta nei sidecar se la lingua dei tag è l\'italiano',
        'en': 'parola inglese, scritta nei sidecar se la lingua dei tag è l\'inglese',
        'sinonimi': 'parole che portano alla voce nella ricerca; non si scrivono mai nei sidecar',
        'padre': 'id della voce sopra; la famiglia intera (lr:hierarchicalSubject) si ricava risalendo i padri',
        'scrivi': 'false: segnale interno, che l\'interprete può usare ma che non si scrive nei sidecar né si trova nella ricerca; assente = true',
        'regole': 'basta una regola per accendere la parola; uno specialista che manca (Vision sul server) si salta',
    },
    'tipi_di_regola': {
        'vision': 'classi: una delle classi di VNClassifyImageRequest sopra la soglia; servizio: VNCalculateImageAestheticsScoresRequest.isUtility (macOS 15)',
        'siglip': 'frase: somiglianza fra la foto e la frase sopra la soglia della parola (SigLIP 2, al massimo 64 token)',
        'pixel': 'misura sui pixel a piena risoluzione: saturazione (0-255), esposizione, nitidezza, grana; null = soglia da tarare nella prova D100',
        'volti': 'min: quanti volti almeno; area_min: frazione della foto occupata dal volto più grande',
        'persone': 'min: quante persone almeno, contando volti e sagome di Vision (anche di spalle)',
        'testo': 'scritte lette (OCR), solo dove servono: nessuna regola ancora',
        'scena': 'modello places365: probabilità che la foto sia un interno (somma delle scene interne di Places365) almeno interno_min; solo sul server',
        'oggetti': 'modello oiv7: un riquadro di una delle classi Open Images V7 (YOLOv8s-OIV7) con sicurezza almeno min; solo sul server',
    },
    'soglie': {'vision': None, 'siglip': None, 'nota': 'da fissare dopo la prima misura della prova D100'},
    'voci': [],
}
for vid, _ in sequenza:
    v = voci[vid]
    e = {'id': vid, 'it': v['it'], 'en': v['en']}
    if v['sin_it'] or v['sin_en']:
        e['sinonimi'] = {}
        if v['sin_it']: e['sinonimi']['it'] = v['sin_it']
        if v['sin_en']: e['sinonimi']['en'] = v['sin_en']
    if v['padre']:
        e['padre'] = v['padre']
    if 'nascosta' in v['opz']:
        e['scrivi'] = False
    e['regole'] = regole(v)
    uscita['voci'].append(e)

for e in errori: print('ERRORE', e)
for a in avvisi: print('avviso', a)
print(f'voci {len(voci)}, classi di Vision {len(classi)} (accorpate {len(accorpate)}), voci senza Vision '
      f'{sum(1 for v in voci.values() if not v["vision"])}, livelli max {max(len(v["catena"]) for v in voci.values())}')
if errori:
    sys.exit(1)
json.dump(uscita, open(out_path, 'w', encoding='utf-8'), ensure_ascii=False, indent=1)

if rev_path:
    with open(rev_path, 'w', encoding='utf-8') as f:
        f.write('# Dizionario di Archivista: tutte le voci per famiglia\n\n')
        f.write('Generato da `costruisci.py`. Ogni riga: parola (inglese) · classi di Vision · sinonimi. '
                'Il rientro è la famiglia.\n\n')
        for vid, d in sequenza:
            v = voci[vid]
            pezzi = [f'**{v["it"]}** ({v["en"]})']
            if v['vision'] and v['vision'] != [vid]: pezzi.append('Vision: ' + ', '.join(v['vision']))
            elif not v['vision']: pezzi.append('senza Vision')
            if v['sin_it']: pezzi.append('sin: ' + ', '.join(v['sin_it']))
            if 'nascosta' in v['opz']: pezzi.append('nascosta: non si scrive')
            f.write('  ' * d + '- ' + ' · '.join(pezzi) + '\n')
