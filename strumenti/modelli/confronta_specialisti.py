"""Misure di riferimento in Python per confrontare gli specialisti Rust di nucleo (prova D100, misura.py, senza SigLIP né SegFormer).
Uso: python confronta_specialisti.py <cartella_modelli> <yolo_oiv7.onnx> <foto>...   → una riga JSON per foto, nella forma di
`specialisti_prova` (cargo run --release -p nucleo --bin specialisti_prova -- <cartella_modelli> <foto>...).
La cartella modelli ha i nomi di nucleo (yunet-2023mar.onnx, dfine-s-crowd.onnx, places365-resnet18-fp16.onnx); il file di YOLO
può essere l'ONNX di riferimento. Versioni provate: onnxruntime 1.26.0, opencv-python-headless 4.13.0.92, numpy 2.4.4."""
import json, os, sys, time
from pathlib import Path
os.environ.setdefault("ORT_DISABLE_TELEMETRY", "1")
import cv2
import numpy as np
import onnxruntime as ort

THREAD = int(os.environ.get("THREAD", "2")); SOGLIA_PERSONA = 0.6
cv2.setNumThreads(THREAD)
RIS = Path(__file__).resolve().parents[2] / "Risorse"
MOD, YOLO, DIZ, FOTO = sys.argv[1], sys.argv[2], RIS / "dizionario.json", sys.argv[3:]


def sess(path):
    o = ort.SessionOptions(); o.intra_op_num_threads = THREAD; o.inter_op_num_threads = 1
    return ort.InferenceSession(path, o, providers=["CPUExecutionProvider"])


def pixel(bgr):
    small = cv2.resize(bgr, None, fx=0.25, fy=0.25, interpolation=cv2.INTER_AREA)
    sat = float(cv2.cvtColor(small, cv2.COLOR_BGR2HSV)[..., 1].mean())
    lum = float(cv2.cvtColor(small, cv2.COLOR_BGR2GRAY).mean())
    h, w = bgr.shape[:2]; nit, gr = [], []
    r = min(256, h // 6, w // 6)  # 3x3 riquadri a piena risoluzione
    for y in (h // 6, h // 2, 5 * h // 6):
        for x in (w // 6, w // 2, 5 * w // 6):
            g = cv2.cvtColor(bgr[y - r:y + r, x - r:x + r], cv2.COLOR_BGR2GRAY)
            nit.append(cv2.Laplacian(g, cv2.CV_32F).var())
            gr.append(np.median(np.abs(g.astype(np.float32) - cv2.GaussianBlur(g, (0, 0), 1.5))))
    return {"saturazione": round(sat, 1), "esposizione": round(lum, 1),
            "nitidezza": round(float(max(nit)), 1), "grana": round(float(np.median(gr)), 2)}


def volti(yunet, bgr, lato=1280):
    h, w = bgr.shape[:2]; k = min(1.0, lato / max(h, w))
    im = cv2.resize(bgr, (int(w * k), int(h * k)), interpolation=cv2.INTER_AREA)
    yunet.setInputSize((im.shape[1], im.shape[0]))
    r = yunet.detect(im)[1]
    if r is None: return 0, 0.0
    return len(r), float(max(f[2] * f[3] for f in r) / (im.shape[0] * im.shape[1]))


def persone(dfine, rgb):
    x = cv2.resize(rgb, (960, 640), interpolation=cv2.INTER_AREA).astype(np.float32) / 255
    lg = dfine.run(None, {"pixel_values": x.transpose(2, 0, 1)[None]})[0][0, :, 0]
    return int((1 / (1 + np.exp(-lg)) > SOGLIA_PERSONA).sum())


MEAN, STD = np.array([0.485, 0.456, 0.406], np.float32), np.array([0.229, 0.224, 0.225], np.float32)
OIV7_PIANTE = ("Tree", "Flower", "Houseplant", "Flowerpot", "Plant", "Rose", "Lily", "Sunflower",
               "Palm tree", "Maple", "Willow", "Christmas tree")
places = sess(f"{MOD}/places365-resnet18-fp16.onnx")
scene = [l.split()[0][3:] for l in open(RIS / "places365/categories_places365.txt")]
interno = np.array([int(l.split()[1]) == 1 for l in open(RIS / "places365/IO_places365.txt")])
yolo = sess(YOLO)
piante = {int(k): v for k, v in json.load(open(RIS / "oiv7_names.json")).items() if v in OIV7_PIANTE}


def places365(rgb):
    x = (cv2.resize(rgb, (224, 224), interpolation=cv2.INTER_AREA).astype(np.float32) / 255 - MEAN) / STD
    z = places.run(None, {places.get_inputs()[0].name: x.transpose(2, 0, 1)[None]})[0][0]
    p = np.exp(z - z.max()); p /= p.sum()
    return {"interno": round(float(p[interno].sum()), 4), "scene": {scene[i]: round(float(p[i]), 3) for i in np.argsort(-p)[:3]}}


def oiv7(rgb):
    h, w = rgb.shape[:2]; k = 640 / max(h, w)  # letterbox, niente ritaglio
    im = np.full((640, 640, 3), 114, np.uint8)
    r = cv2.resize(rgb, (int(w * k), int(h * k)), interpolation=cv2.INTER_AREA); im[:r.shape[0], :r.shape[1]] = r
    o = yolo.run(None, {"images": (im.astype(np.float32) / 255).transpose(2, 0, 1)[None]})[0][0]
    cls, conf = o[4:].argmax(0), o[4:].max(0)
    return {piante[c]: round(float(conf[cls == c].max()), 3) for c in set(cls[conf > 0.1].tolist()) & set(piante)}


def interprete(voci, misure):  # identica a misura.py, senza SigLIP (soglia 1: nessuna accesa)
    accese = []
    for v in voci:
        for r in v["regole"]:
            t = r["tipo"]
            if t == "siglip": ok = False
            elif t == "pixel":
                x = misure["pixel"].get(r["misura"])
                ok = (x is not None and (r.get("max") is not None or r.get("min") is not None)
                      and (r.get("max") is None or x <= r["max"]) and (r.get("min") is None or x >= r["min"]))
            elif t == "volti": ok = misure["volti"] >= r["min"] and misure["area_volto"] >= r.get("area_min", 0)
            elif t == "persone": ok = misure["persone"] >= r["min"]
            elif t == "scena": ok = misure["places365"]["interno"] >= r["interno_min"]
            elif t == "oggetti": ok = max([misure["oiv7"].get(c, 0) for c in r["classi"]] + [0]) >= r["min"]
            else: ok = False
            if ok: accese.append(v["id"]); break
    return accese


voci = json.load(open(DIZ))["voci"]
def yn(soglia): return cv2.FaceDetectorYN.create(f"{MOD}/yunet-2023mar.onnx", "", (320, 320), soglia)
y08, y09 = yn(0.8), yn(0.9)
dfine = sess(f"{MOD}/dfine-s-crowd.onnx")
for f in FOTO:
    bgr = cv2.imread(f); rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
    T = {}
    t0 = time.perf_counter(); px = pixel(bgr); T["pixel"] = time.perf_counter() - t0
    t0 = time.perf_counter(); nv, av = volti(y08, bgr); T["volti"] = time.perf_counter() - t0
    nv9, av9 = volti(y09, bgr)
    nv640, av640 = volti(y08, bgr, 640); nv640_9, av640_9 = volti(y09, bgr, 640)
    t0 = time.perf_counter(); npers = persone(dfine, rgb); T["persone"] = time.perf_counter() - t0
    k = min(1.0, 1024 / max(rgb.shape[:2]))
    t0 = time.perf_counter(); rgb1k = cv2.resize(rgb, None, fx=k, fy=k, interpolation=cv2.INTER_AREA); T["riduzione"] = time.perf_counter() - t0
    t0 = time.perf_counter(); pl = places365(rgb1k); T["places365"] = time.perf_counter() - t0
    t0 = time.perf_counter(); ov = oiv7(rgb1k); T["oiv7"] = time.perf_counter() - t0
    m = {"pixel": px, "volti": nv, "area_volto": av, "persone": npers, "places365": pl, "oiv7": ov}
    print(json.dumps({"foto": f, "misure": m, "tempi": T, "parole": interprete(voci, m),
                      "volti_variazioni": {"1280@0.9": [nv9, av9], "640@0.8": [nv640, av640], "640@0.9": [nv640_9, av640_9]}}, ensure_ascii=False), flush=True)
