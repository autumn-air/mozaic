#!/bin/sh
set -e
cd "$(dirname "$0")/guest"
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
mkdir -p ../out
for feature in block-index rogue-spawn runaway reactor; do
  cargo build -q --release --target wasm32-unknown-unknown --features "$feature"
  wasm-tools component new target/wasm32-unknown-unknown/release/guest.wasm -o "../out/$feature.wasm"
done
cargo build -q --release --target wasm32-wasip2 --features rogue-wasi
cp target/wasm32-wasip2/release/guest.wasm ../out/rogue-wasi.wasm
