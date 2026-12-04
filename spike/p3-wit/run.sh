#!/bin/sh
set -e
cd "$(dirname "$0")"
mkdir -p out
rust() { cargo run -q --release --manifest-path rust-side/Cargo.toml -- "$@"; }
cargo run -q --release --manifest-path gen/Cargo.toml -- wit/terminal.wit generated
rust emit out/fixture.json
bun ts-side/roundtrip.ts 1
rust check out/ts-encoded.json
rust reject out/invalid.jsonl
rust reencode out/random.json out/random-rust.json
bun ts-side/roundtrip.ts 2
