# syntax=docker/dockerfile:1

FROM node:24-bookworm-slim AS assets
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
# Vite bakes these into the bundle: they are where the *browser* reaches Reverb, not the server.
ARG VITE_REVERB_APP_KEY
ARG VITE_REVERB_HOST=localhost
ARG VITE_REVERB_PORT=8080
ARG VITE_REVERB_SCHEME=http
RUN npm run build

FROM rust:1-bookworm AS build
WORKDIR /app
COPY . .
# .cargo/config.toml puts intermediates under $CARGO_HOME/build, so cache that next to the registry.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/build \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
    && cp target/release/laravel-rust-skeleton /usr/local/bin/sidiagram

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --home-dir /app sidiagram
WORKDIR /app
COPY --from=build /usr/local/bin/sidiagram /usr/local/bin/sidiagram
COPY resources/views resources/views
COPY --from=assets /app/public public
RUN rm -f public/hot && mkdir -p storage/app storage/logs && chown -R sidiagram storage
USER sidiagram

ENV APP_NAME=SiDiagram \
    APP_ENV=production \
    APP_DEBUG=false \
    LOG_CHANNEL=stderr \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000 \
    DB_CONNECTION=mariadb \
    BROADCAST_CONNECTION=reverb

EXPOSE 8000
# ponytail: migrate on boot is fine for one app container; move it to a deploy step before running several replicas.
CMD ["sh", "-c", "sidiagram migrate --force && exec sidiagram"]
