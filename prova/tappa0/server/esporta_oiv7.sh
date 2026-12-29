#!/bin/sh
# Esporta YOLOv8s-OIV7 in ONNX: per l'immagine del server, e per la Release `modelli-1` da cui lo scarica l'app.
# Il file contiene la data: rifatto ha un altro sha256, quindi per l'app vale quello pubblicato (`nucleo/src/modelli.rs`).
# Su Hugging Face un ONNX già pronto non c'è. Fonte: yolov8s-oiv7.pt ufficiale di Ultralytics (release ultralytics/assets v8.3.0,
# AGPL-3.0, compatibile con la GPL-3.0 di Archivista perché resta un file separato, mai incluso nel repository).
# Provato il 15/12/2026 su Python 3.13: l'uscita coincide con l'ONNX di riferimento (massima differenza 1e-6 sulle classi, 1e-3 sulle caselle in pixel).
# Uso: sh esporta_oiv7.sh <cartella_di_lavoro_vuota>   → scrive <cartella>/yolov8s-oiv7.onnx
set -eu
LAV="${1:?serve una cartella di lavoro}"
mkdir -p "$LAV" && cd "$LAV"
export YOLO_OFFLINE=1 ORT_DISABLE_TELEMETRY=1

curl -sSL -o yolov8s-oiv7.pt https://github.com/ultralytics/assets/releases/download/v8.3.0/yolov8s-oiv7.pt
echo "4663086e1b8edbc4202a9ec589b03195ed149ef8aa8beeb4b503e0e35ff1731a  yolov8s-oiv7.pt" | sha256sum -c -

python3 -m venv venv
./venv/bin/pip install -q torch==2.6.0 torchvision==0.21.0 --index-url https://download.pytorch.org/whl/cpu
./venv/bin/pip install -q ultralytics==8.3.0 numpy==1.26.4 onnx==1.18.0 onnxslim==0.1.34 onnxruntime==1.22.0

./venv/bin/python - <<'PY'
from ultralytics import YOLO
# imgsz 640, forma fissa 1x3x640x640, uscita 1x605x8400 (4 caselle + 601 classi), opset 18, come l'ONNX di riferimento
YOLO("yolov8s-oiv7.pt").export(format="onnx", imgsz=640, simplify=True, opset=18, dynamic=False, batch=1, half=False)
PY
ls -l yolov8s-oiv7.onnx
