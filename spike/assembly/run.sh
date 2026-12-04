#!/bin/sh
set -e
cd "$(dirname "$0")"
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
DAEMON=./daemon/target/release/daemon
ELECTRON=./app/node_modules/.bin/electron

build() {
  cargo run -q --release --manifest-path ../p3-wit/gen/Cargo.toml -- wit/blocks.wit generated > /dev/null
  cp generated/blocks_events.ts app/generated/
  cargo build -q --release --manifest-path fold/Cargo.toml --target wasm32-unknown-unknown
  mkdir -p out
  wasm-tools component new fold/target/wasm32-unknown-unknown/release/fold.wasm -o out/fold.wasm
  cargo build -q --release --manifest-path agent/Cargo.toml --target wasm32-wasip2
  cp agent/target/wasm32-wasip2/release/agent.wasm out/agent.wasm
  cargo build -q --release --manifest-path daemon/Cargo.toml
  bun build app/renderer.ts --outfile app/dist/renderer.js --target browser > /dev/null
}

daemon_running() { nc -z 127.0.0.1 7777 2>/dev/null; }

start_daemon() {
  nohup "$DAEMON" >> out/daemon.log 2>&1 &
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    nc -z 127.0.0.1 7777 2>/dev/null && return 0
    sleep 0.3
  done
  echo "daemon did not start; see out/daemon.log" >&2
  return 1
}

window() { MOZAIC_SCENARIO_PHASE="$1" "$ELECTRON" app >> out/electron.log 2>&1; }

case "$1" in
  --stop)
    pkill -f "$DAEMON" || true
    ;;
  --scenario)
    build
    pkill -f "$DAEMON" || true
    export MOZAIC_SCENARIO=1 MOZAIC_SNAPSHOT_EVERY=4
    rm -f out/scenario.db* out/*.png out/daemon.log out/electron.log
    start_daemon
    window a
    sleep 1
    window b
    pkill -9 -f "$DAEMON"
    sleep 0.5
    start_daemon
    window c
    pkill -f "$DAEMON" || true
    cat out/daemon.log
    sqlite3 out/scenario.db "SELECT kind, count(*) FROM events GROUP BY kind; SELECT 'snapshots', count(*) FROM snapshots;"
    ;;
  --doc-scenario)
    build
    pkill -f "$DAEMON" || true
    export MOZAIC_SCENARIO=1
    rm -f out/scenario.db* out/doc-*.png out/daemon.log out/electron.log
    start_daemon
    window doc
    sleep 1
    window doc-reattach
    pkill -f "$DAEMON" || true
    grep -h "doc " out/electron.log
    sqlite3 out/scenario.db "SELECT kind, count(*) FROM events GROUP BY kind;"
    ;;
  --pipe-scenario)
    build
    pkill -f "$DAEMON" || true
    export MOZAIC_SCENARIO=1
    rm -f out/scenario.db* out/pipe-*.png out/daemon.log out/electron.log out/agent-stderr.log
    start_daemon
    window pipe
    pkill -f "$DAEMON" || true
    grep -h "pipe " out/electron.log
    grep -c "ls -G /" out/scenario-home/.zsh_history | xargs echo "history entries with the pipe:"
    grep "ls -G /" out/scenario-home/.zsh_history | sed -E 's/^: [0-9]+:0;//'
    ;;
  --clear-scenario)
    build
    pkill -f "$DAEMON" || true
    export MOZAIC_SCENARIO=1
    rm -f out/scenario.db* out/clear-*.png out/daemon.log out/electron.log out/agent-stderr.log
    start_daemon
    window clear
    sleep 1
    window c
    pkill -f "$DAEMON" || true
    grep -h "blocks after clear\|answer after clear\|snapshot had" out/electron.log
    grep -h "cleared\|Claude agent session" out/daemon.log
    grep -c "phase=register" out/agent-stderr.log
    ;;
  --agent-scenario)
    build
    pkill -f "$DAEMON" || true
    export MOZAIC_SCENARIO=1
    rm -f out/scenario.db* out/agent-*.png out/daemon.log out/electron.log out/agent-stderr.log
    echo "This check asks Claude to run a command that needs your approval."
    echo "Approve or reject it in the Mozaic window when the notification appears. Nothing approves it for you."
    start_daemon
    window agent
    pkill -f "$DAEMON" || true
    cat out/daemon.log
    sqlite3 out/scenario.db "SELECT kind, count(*) FROM events GROUP BY kind;"
    ;;
  *)
    build
    daemon_running || start_daemon
    window ""
    echo "The window closed; the shell keeps running. Reopen with ./run.sh, stop with ./run.sh --stop."
    ;;
esac
