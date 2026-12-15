# Archivista server. Contesto = radice del repository:
#   docker build -f prova/tappa0/server/Dockerfile -t archivista-server .
FROM rust:1-trixie AS build
WORKDIR /src
COPY Risorse Risorse
COPY prova/tappa0 prova/tappa0
# solo il server: l'app Tauri vuole librerie di sistema che qui non servono
RUN cd prova/tappa0 && cargo build --release -p server

# YOLOv8s-OIV7: su Hugging Face non c'è in ONNX, lo esporta lo script (versioni fissate lì).
# Python 3.12: numpy 1.26.4 non ha pacchetti pronti per la 3.13 di trixie.
FROM python:3.12-slim-bookworm AS oiv7
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl libgl1 libglib2.0-0 \
    && rm -rf /var/lib/apt/lists/*
COPY prova/tappa0/server/esporta_oiv7.sh /esporta_oiv7.sh
RUN sh /esporta_oiv7.sh /lavoro

# trixie anche per costruire: ONNX Runtime precompilato (ort) vuole glibc 2.38 o più (con bookworm il link fallisce)
FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libstdc++6 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 archivista && mkdir /modelli && chown archivista /modelli
COPY --from=build /src/prova/tappa0/target/release/archivista-server /usr/local/bin/archivista-server
COPY --from=oiv7 /lavoro/yolov8s-oiv7.onnx /usr/local/share/archivista/yolov8s-oiv7.onnx
ENV ORT_DISABLE_TELEMETRY=1
USER archivista
VOLUME /modelli
EXPOSE 8095
CMD ["archivista-server"]
