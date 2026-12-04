#!/bin/sh
set -e
cd "$(dirname "$0")"
mkdir -p sandbox
export CLAUDE_CONFIG_DIR="$HOME/.config/mozaic/claude-test"
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
(cd guest && cargo build --quiet --release --target wasm32-wasip2)
(cd host && cargo build --quiet --release)
exec host/target/release/host \
  guest/target/wasm32-wasip2/release/guest.wasm \
  "$(realpath ../p2-acp/agent/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js)" \
  "$(command -v node)" \
  sandbox
