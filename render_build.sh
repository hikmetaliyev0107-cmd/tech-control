#!/usr/bin/env bash
set -euo pipefail

BIN_URL="https://github.com/hikmetaliyev0107-cmd/tech-control/releases/download/rust-bin-latest/tech-control-server"

echo "Downloading prebuilt Linux Rust binary..."
curl -fsSL --retry 3 "$BIN_URL" -o ./tech-control-server
chmod +x ./tech-control-server

if [ ! -s ./tech-control-server ]; then
  echo "ERROR: Downloaded tech-control-server is empty"
  exit 1
fi

if [ ! -f ./dist/index.html ]; then
  echo "ERROR: ./dist/index.html missing"
  exit 1
fi

echo "Prebuilt Rust binary & dist ready:"
ls -lh ./tech-control-server ./dist/index.html
chmod +x ./tech-control-server
ls -lh ./tech-control-server ./dist/index.html
