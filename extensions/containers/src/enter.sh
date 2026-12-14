PATH="$PATH:/usr/local/bin:/opt/homebrew/bin:/Applications/Docker.app/Contents/Resources/bin"

name=$MOZAIC_CONTAINER_NAME
folder=$MOZAIC_CONTAINER_FOLDER

say() {
  printf '\033[2m%s\033[0m\n' "$*"
}

fail() {
  printf '\033[31m%s\033[0m\n' "$*"
  printf '\033[2m%s\033[0m\n' "Pick This Mac under the input to use a shell on your Mac instead."
  exit 1
}

command -v docker >/dev/null 2>&1 || fail "Docker isn't installed, so this terminal can't run in a container."
if ! docker info >/dev/null 2>&1; then
  app=${MOZAIC_DOCKER_APP:-/Applications/Docker.app}
  [ -d "$app" ] || fail "Docker isn't running. Start Docker Desktop, then pick Rebuild container or Docker under the input."
  say "Starting Docker Desktop…"
  open -a "$app" || fail "Docker Desktop didn't open."
  waited=0
  until docker info >/dev/null 2>&1; do
    [ "$waited" -lt "${MOZAIC_DOCKER_WAIT:-120}" ] || fail "Docker isn't running yet. Wait for Docker Desktop, then pick Rebuild container or Docker under the input."
    sleep 1
    waited=$((waited + 1))
  done
fi

if [ -n "$MOZAIC_CONTAINER_NOTE" ]; then
  say "$MOZAIC_CONTAINER_NOTE"
fi

if [ -n "$MOZAIC_CONTAINER_REBUILD" ]; then
  say "Removing $name to start it fresh…"
  docker rm -f "$name" >/dev/null 2>&1
fi

running=$(docker inspect -f '{{.State.Running}}' "$name" 2>/dev/null)
if [ -z "$running" ]; then
  image=$MOZAIC_CONTAINER_IMAGE
  if [ -n "$MOZAIC_CONTAINER_DOCKERFILE" ]; then
    image=$name
    say "Building $image from $MOZAIC_CONTAINER_DOCKERFILE…"
    docker build -t "$image" -f "$MOZAIC_CONTAINER_DOCKERFILE" "$MOZAIC_CONTAINER_CONTEXT" || fail "The image didn't build."
  fi
  set --
  for port in $MOZAIC_CONTAINER_PORTS; do
    case $port in
      *:*) set -- "$@" -p "$port" ;;
      *) set -- "$@" -p "$port:$port" ;;
    esac
  done
  say "Starting a container for $folder from $image…"
  docker run -d --init --name "$name" --label "dev.mozaic.folder=$folder" \
    -v "$folder:$folder" -v "$ZDOTDIR:$ZDOTDIR:ro" -v mozaic-agents:/opt/mozaic -w "$folder" \
    -e CLAUDE_CONFIG_DIR=/opt/mozaic/claude -e IS_SANDBOX=1 "$@" \
    --entrypoint tail "$image" -f /dev/null >/dev/null || fail "The container didn't start."
  docker exec -u 0 "$name" sh -c 'mkdir -p /opt/mozaic/claude && chmod 777 /opt/mozaic/claude; ln -sf /opt/mozaic/bin/claude /usr/local/bin/claude' >/dev/null 2>&1
elif [ "$running" = false ]; then
  say "Starting $name…"
  docker start "$name" >/dev/null || fail "The container didn't start."
fi

set -- -it -w "$MOZAIC_CONTAINER_CWD" -e TERM -e COLORTERM -e TERM_PROGRAM -e MOZAIC_TERMINAL
if [ -n "$MOZAIC_CONTAINER_USER" ]; then
  set -- "$@" -u "$MOZAIC_CONTAINER_USER"
fi

if docker exec "$name" sh -c 'command -v zsh' >/dev/null 2>&1; then
  exec docker exec "$@" -e ZDOTDIR -e MOZAIC_TERMINAL_KEY -e MOZAIC_KEEP_PROMPT_EOL_MARK "$name" zsh -il
fi
say "This image has no zsh, so this shell shows without blocks."
exec docker exec "$@" "$name" sh -c 'command -v bash >/dev/null && exec bash -l || exec sh -l'
