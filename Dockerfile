FROM oven/bun:1-alpine AS frontend
WORKDIR /app

RUN apk add --no-cache nodejs

COPY package.json bun.lock ./
RUN --mount=type=cache,id=hubarr-bun-cache,target=/root/.bun/install/cache \
    bun install --frozen-lockfile

COPY index.html tsconfig.json tsconfig.app.json tsconfig.node.json vite.config.ts ./
COPY src ./src
ARG VITE_TARGET=web
ENV VITE_TARGET=${VITE_TARGET}
RUN bun run build

FROM rust:1-slim AS backend
WORKDIR /server

COPY server/Cargo.toml server/Cargo.lock ./
COPY server/crates ./crates

RUN --mount=type=cache,id=hubarr-cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=hubarr-cargo-target,target=/server/target,sharing=locked \
    cargo build --release --locked --bin hubarr \
    && cp target/release/hubarr /server/hubarr

FROM debian:bookworm-slim AS runtime
WORKDIR /app

RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && mkdir -p /data

COPY --from=backend /server/hubarr ./hubarr
COPY --from=frontend /app/dist ./dist

ENV STATIC_DIR=/app/dist

EXPOSE 3000
CMD ["./hubarr"]
