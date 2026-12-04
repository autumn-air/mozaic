#!/bin/sh
set -e
cd "$(dirname "$0")"
./build-guests.sh
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
cargo run -q --release --manifest-path host/Cargo.toml
