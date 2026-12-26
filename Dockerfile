# syntax=docker/dockerfile:1

FROM node:22-slim AS css-builder
WORKDIR /build
COPY package.json package-lock.json ./
RUN npm ci --omit=optional
COPY src ./src
COPY static ./static
RUN npm run build:assets

FROM rust:1-bookworm AS builder
WORKDIR /build

# Cache dependency compilation separately from application source
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src && echo "fn main() {}" > src/main.rs && echo "" > src/lib.rs
RUN cargo build --release && rm -rf src

# Copy actual source, migrations, and static assets (embedded via rust-embed in --release)
COPY src ./src
COPY static ./static
COPY --from=css-builder /build/static/shared/tailwind.css ./static/shared/tailwind.css
COPY --from=css-builder /build/static/shared/htmx.min.js ./static/shared/htmx.min.js
RUN touch src/main.rs src/lib.rs && cargo build --release && strip target/release/cashcompass

FROM debian:bookworm-slim AS runtime
ARG VERSION=dev
WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tzdata \
    && rm -rf /var/lib/apt/lists/* \
    && mkdir -p /data

COPY --from=builder /build/target/release/cashcompass /usr/local/bin/cashcompass

VOLUME /data
ENV CASHCOMPASS_DB_PATH=/data/cashcompass.db
ENV CASHCOMPASS_PORT=8080
ENV RUST_LOG=info
EXPOSE 8080

CMD ["cashcompass"]
