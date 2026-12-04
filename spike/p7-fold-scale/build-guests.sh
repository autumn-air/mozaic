#!/bin/sh
set -e
cd "$(dirname "$0")/guest"
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
mkdir -p ../out
target=wasm32-unknown-unknown
cargo build -q --release --target $target --features blocks
wasm-tools component new target/$target/release/guest.wasm -o ../out/blocks.wasm
RUSTFLAGS="-C link-arg=-zstack-size=65536" cargo build -q --profile small --target $target --features blocks --target-dir target/small-stack
wasm-tools component new target/small-stack/$target/small/guest.wasm -o ../out/blocks-small.wasm
RUSTFLAGS="-C link-arg=-zstack-size=65536" cargo build -q --profile small --target $target --features tiny --target-dir target/small-stack-tiny
wasm-tools component new target/small-stack-tiny/$target/small/guest.wasm -o ../out/tiny.wasm
