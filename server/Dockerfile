FROM rust:bookworm AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY migrations ./migrations
COPY src ./src
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/build/target \
    cargo build --release --locked \
    && cp /build/target/release/photoviewer-server /tmp/photoviewer-server

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ffmpeg ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*
RUN useradd --system --uid 10001 --create-home photoviewer
WORKDIR /app
COPY --from=builder /tmp/photoviewer-server /usr/local/bin/photoviewer-server
RUN mkdir -p /app/data/thumbnails && chown -R photoviewer:photoviewer /app/data
USER photoviewer
EXPOSE 8787
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
  CMD curl --fail --silent http://127.0.0.1:8787/health >/dev/null || exit 1
ENTRYPOINT ["photoviewer-server"]
