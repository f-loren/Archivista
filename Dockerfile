# syntax=docker/dockerfile:1

FROM golang:bookworm AS builder
WORKDIR /src

# Allow downloading the exact toolchain declared in go.mod when base image lags behind.
ENV GOTOOLCHAIN=auto
COPY go.mod go.sum ./
RUN go mod download

COPY cmd/ ./cmd/
COPY internal/ ./internal/
RUN CGO_ENABLED=0 GOOS=linux go build -trimpath -ldflags="-s -w" -o /out/archivista-server ./cmd/server

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
      libvips-tools \
      libraw-bin \
      libheif-examples \
      libimage-exiftool-perl \
      ca-certificates \
      curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 archivista \
    && useradd --uid 10001 --gid 10001 --no-create-home --shell /usr/sbin/nologin archivista \
    && mkdir -p /data/db /data/previews /photos /app/frontend \
    && chown -R 10001:10001 /data /app

COPY --from=builder /out/archivista-server /usr/local/bin/archivista-server
COPY --chown=10001:10001 frontend/ /app/frontend/

ENV ARCHIVISTA_ADDR=0.0.0.0:8090 \
    ARCHIVISTA_PHOTOS=/photos \
    ARCHIVISTA_DB=/data/db/archivista.db \
    ARCHIVISTA_CACHE=/data/previews \
    ARCHIVISTA_FRONTEND=/app/frontend

USER 10001:10001
EXPOSE 8090

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
  CMD curl -fsS http://127.0.0.1:8090/api/health || exit 1

ENTRYPOINT ["/usr/local/bin/archivista-server"]
