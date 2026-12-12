[ -n "$MOZAIC_ONLY_PATH" ] || PATH="$PATH:/usr/local/bin:/opt/homebrew/bin:/Applications/Docker.app/Contents/Resources/bin"

if command -v docker >/dev/null 2>&1; then
  if docker info >/dev/null 2>&1; then echo docker=running; else echo docker=stopped; fi
elif [ -d "${MOZAIC_DOCKER_APP:-/Applications/Docker.app}" ]; then
  echo docker=stopped
else
  echo docker=missing
fi

major=$(sw_vers -productVersion 2>/dev/null | cut -d. -f1)
if [ "$(uname -m)" != arm64 ] || [ "${major:-0}" -lt 26 ]; then
  echo apple=unsupported
elif ! command -v container >/dev/null 2>&1; then
  echo apple=missing
elif container system status >/dev/null 2>&1; then
  echo apple=running
else
  echo apple=stopped
fi
