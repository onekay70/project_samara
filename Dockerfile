# SAMARA produk — multi-stage. Bina: docker build -t samara:local .
# Jalankan: lihat docker-compose.yml atau docs/DEPLOY.md § Docker.

# MSRV tertinggi dalam Cargo.lock: uuid 1.29.3 perlukan rust-version 1.89.
# (Lockfile lama pun sudah perlukan >1.84, jadi rust:1.84 tidak lagi sesuai.)
FROM rust:1.89-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps ./apps
# Warm deps then full release binary
RUN cargo build --release -p samara

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home /app --shell /usr/sbin/nologin samara

WORKDIR /app
COPY --from=build /src/target/release/samara /app/samara
COPY --from=build /src/crates/samara_core/static /app/static/core
COPY --from=build /src/apps/samara/static /app/static/app

ENV BIND_ADDR=0.0.0.0:3500 \
    SAMARA_CORE_STATIC=/app/static/core \
    SAMARA_APP_STATIC=/app/static/app \
    RUST_LOG=samara=info,samara_core=info,tower_http=info,sqlx=warn \
    LOG_JSON=true

USER samara
EXPOSE 3500
HEALTHCHECK --interval=30s --timeout=5s --start-period=40s --retries=3 \
  CMD curl -fsS "http://127.0.0.1:3500/health" || exit 1

ENTRYPOINT ["/app/samara"]
