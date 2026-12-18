FROM rust:slim-bookworm AS builder

RUN apt-get update && apt-get install -y --no-install-recommends \
    curl ca-certificates pkg-config libssl-dev \
    && rm -rf /var/lib/apt/lists/*

RUN rustup target add wasm32-unknown-unknown

RUN curl -fsSL https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz \
    | tar -xz -C /usr/local/bin

WORKDIR /app
COPY Cargo.toml Cargo.lock* ./
COPY .cargo ./.cargo
COPY rust-shared ./rust-shared
COPY rust-backend ./rust-backend
COPY rust-frontend ./rust-frontend
COPY static ./static

ENV CARGO_BUILD_JOBS=1

RUN cd rust-frontend && trunk build --release
RUN cargo build --release -p tech-control-server

FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /app/target/release/tech-control-server /app/tech-control-server
COPY --from=builder /app/dist /app/dist
COPY static /app/static
COPY data /app/data
COPY TechControl.apk /app/TechControl.apk

RUN mkdir -p /app/uploads

ENV PORT=8000
EXPOSE 8000

CMD ["./tech-control-server"]
