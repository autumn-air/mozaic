#!/bin/sh
set -e
cd "$(dirname "$0")"
./build-guests.sh
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
cargo build -q --release --manifest-path host/Cargo.toml
host=host/target/release/host
echo "| fold | measure | value |"
echo "|---|---|---|"
$host sizes out/tiny-whole.wasm out/tiny-queries.wasm out/tiny-view.wasm out/blocks-whole.wasm out/blocks-queries.wasm out/blocks-view.wasm
$host reads out/blocks-whole.wasm out/blocks-queries.wasm out/blocks-view.wasm
