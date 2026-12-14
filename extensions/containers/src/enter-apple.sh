[ -n "$MOZAIC_ONLY_PATH" ] || PATH="$PATH:/usr/local/bin:/opt/homebrew/bin"

name=$MOZAIC_CONTAINER_NAME
folder=$MOZAIC_CONTAINER_FOLDER
shared="${MOZAIC_APPLE_HOME:-$HOME/Library/Application Support/Mozaic/containers}"

say() {
  printf '\033[2m%s\033[0m\n' "$*"
}

fail() {
  printf '\033[31m%s\033[0m\n' "$*"
  printf '\033[2m%s\033[0m\n' "Pick This Mac under the input to use a shell on your Mac instead."
  exit 1
}

command -v container >/dev/null 2>&1 || fail "Apple's container isn't installed. Download it from https://github.com/apple/container/releases, then pick Rebuild container or Apple container under the input."

if ! container system status >/dev/null 2>&1; then
  say "Starting Apple's container services…"
  container system start || fail "Apple's container services didn't start."
fi

if [ -n "$MOZAIC_CONTAINER_NOTE" ]; then
  say "$MOZAIC_CONTAINER_NOTE"
fi

if [ -n "$MOZAIC_CONTAINER_REBUILD" ]; then
  say "Removing $name to start it fresh…"
  container delete --force "$name" >/dev/null 2>&1
fi

if container list --quiet 2>/dev/null | grep -qx "$name"; then
  :
elif container list --all --quiet 2>/dev/null | grep -qx "$name"; then
  say "Starting $name…"
  container start "$name" >/dev/null || fail "The container didn't start."
else
  image=$MOZAIC_CONTAINER_IMAGE
  if [ -n "$MOZAIC_CONTAINER_DOCKERFILE" ]; then
    image=$name
    say "Building $image from $MOZAIC_CONTAINER_DOCKERFILE…"
    container build --tag "$image" --file "$MOZAIC_CONTAINER_DOCKERFILE" "$MOZAIC_CONTAINER_CONTEXT" || fail "The image didn't build."
  fi
  mkdir -p "$shared/claude" && chmod 777 "$shared/claude"
  set --
  for port in $MOZAIC_CONTAINER_PORTS; do
    case $port in
      *:*) set -- "$@" --publish "$port" ;;
      *) set -- "$@" --publish "$port:$port" ;;
    esac
  done
  say "Starting a container for $folder from $image…"
  container run --detach --init --name "$name" --label "dev.mozaic.folder=$folder" \
    --mount "type=bind,source=$folder,target=$folder" \
    --mount "type=bind,source=$ZDOTDIR,target=$ZDOTDIR,readonly" \
    --mount "type=bind,source=$shared,target=/opt/mozaic" \
    --workdir "$folder" \
    --env CLAUDE_CONFIG_DIR=/opt/mozaic/claude --env IS_SANDBOX=1 "$@" \
    --entrypoint tail "$image" -f /dev/null >/dev/null || fail "The container didn't start."
  container exec --user 0 "$name" sh -c 'mkdir -p /opt/mozaic/claude && chmod 777 /opt/mozaic/claude; ln -sf /opt/mozaic/bin/claude /usr/local/bin/claude' >/dev/null 2>&1
fi

set -- --interactive --tty --workdir "$MOZAIC_CONTAINER_CWD" --env TERM --env COLORTERM --env TERM_PROGRAM --env MOZAIC_TERMINAL
if [ -n "$MOZAIC_CONTAINER_USER" ]; then
  set -- "$@" --user "$MOZAIC_CONTAINER_USER"
fi

if container exec "$name" sh -c 'command -v zsh' >/dev/null 2>&1; then
  exec container exec "$@" --env ZDOTDIR --env MOZAIC_TERMINAL_KEY --env MOZAIC_KEEP_PROMPT_EOL_MARK "$name" zsh -il
fi
say "This image has no zsh, so this shell shows without blocks."
exec container exec "$@" "$name" sh -c 'command -v bash >/dev/null && exec bash -l || exec sh -l'
