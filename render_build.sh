#!/usr/bin/env bash
set -euo pipefail

CACHE_ROOT="/opt/render/project/.rust-cache"
mkdir -p "$CACHE_ROOT"
export RUSTUP_HOME="$CACHE_ROOT/rustup"
export CARGO_HOME="$CACHE_ROOT/cargo"
export PATH="$CARGO_HOME/bin:$PATH"

if ! command -v cargo >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable --no-modify-path
fi

export CARGO_BUILD_JOBS=1
cargo build --release -p tech-control-server
cp target/release/tech-control-server ./tech-control-server
chmod +x ./tech-control-server
echo "Rust backend binary built successfully:"
ls -lh ./tech-control-server ./dist/index.html
