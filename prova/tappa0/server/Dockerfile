# Archivista server. Contesto = radice del repository:
#   docker build -f prova/tappa0/server/Dockerfile -t archivista-server .
FROM rust:1-trixie AS build
WORKDIR /src
COPY Risorse Risorse
COPY prova/tappa0 prova/tappa0
# solo il server: l'app Tauri vuole librerie di sistema che qui non servono
RUN cd prova/tappa0 && cargo build --release -p server

# trixie anche per costruire: ONNX Runtime precompilato (ort) vuole glibc 2.38 o più (con bookworm il link fallisce)
FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libstdc++6 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 archivista && mkdir /modelli && chown archivista /modelli
COPY --from=build /src/prova/tappa0/target/release/archivista-server /usr/local/bin/archivista-server
ENV ORT_DISABLE_TELEMETRY=1
USER archivista
VOLUME /modelli
EXPOSE 8095
CMD ["archivista-server"]
