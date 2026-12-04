#!/bin/sh
set -e
cd "$(dirname "$0")"
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
cargo build -q --release --manifest-path daemon/Cargo.toml
bun build app/renderer.ts --outfile app/dist/renderer.js --target browser > /dev/null
mkdir -p out
if [ "$1" = "--scenario" ]; then
  export MOZAIC_P4_SCENARIO=1
  rm -f out/*.png out/metrics.json
fi
./daemon/target/release/daemon &
daemon=$!
./app/node_modules/.bin/electron app > out/electron.log 2>&1 &
electron=$!
wait $daemon || true
kill $electron 2>/dev/null || true
[ -f out/metrics.json ] && cat out/metrics.json
