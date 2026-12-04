#!/bin/sh
set -e
cd "$(dirname "$0")/guest"
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
mkdir -p ../out
target=wasm32-unknown-unknown
export RUSTFLAGS="-C link-arg=-zstack-size=65536"
for model in blocks tiny; do
  for world in whole queries view; do
    cargo build -q --profile small --target $target --features $model,$world --target-dir target/$model-$world
    wasm-tools component new target/$model-$world/$target/small/guest.wasm -o ../out/$model-$world.wasm
  done
done
