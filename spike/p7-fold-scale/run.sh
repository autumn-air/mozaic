#!/bin/sh
set -e
cd "$(dirname "$0")"
./build-guests.sh
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
cargo build -q --release --manifest-path host/Cargo.toml
host=host/target/release/host
echo "| fold | measure | value |"
echo "|---|---|---|"
for fold in tiny blocks-small blocks; do
  $host out/$fold.wasm extensions 100
  $host out/$fold.wasm precompiled 100
  $host out/$fold.wasm instances 1000
  $host out/$fold.wasm streams 1000
done
$host out/blocks-small.wasm state
