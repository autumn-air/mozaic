cache=/tmp/.mozaic-watch.$$
: > "$cache"
trap 'rm -f "$cache"' EXIT
lookup() {
  known=$(sed -n "s/^$1 //p" "$cache" | head -n 1)
  if [ -n "$known" ]; then
    echo "$known"
    return
  fi
  for fd in /proc/[0-9]*/fd/*; do
    case $(readlink "$fd" 2>/dev/null) in
      "socket:[$1]")
        pid=${fd#/proc/}
        pid=${pid%%/*}
        name=$(cat "/proc/$pid/comm" 2>/dev/null)
        terminal=$(tr '\0' '\n' < "/proc/$pid/environ" 2>/dev/null | sed -n 's/^MOZAIC_TERMINAL=//p' | head -n 1)
        echo "$1 $pid ${terminal:--} ${name:-server}" >> "$cache"
        echo "$pid ${terminal:--} ${name:-server}"
        return
        ;;
    esac
  done
}
while :; do
  echo "I $(hostname -i 2>/dev/null | cut -d' ' -f1)"
  seen=" "
  for table in /proc/net/tcp /proc/net/tcp6; do
    [ -r "$table" ] || continue
    sed 1d "$table" | while read -r _ local _ state _ _ _ _ _ inode _; do
      [ "$state" = 0A ] || continue
      echo "$inode ${local##*:} ${local%:*}"
    done
  done | while read -r inode hex address; do
    port=$((0x$hex))
    case $seen in *" $port "*) continue ;; esac
    seen="$seen$port "
    case $address in 0100007F | 00000000000000000000000001000000) scope=local ;; *) scope=any ;; esac
    found=$(lookup "$inode")
    echo "S $port $scope ${found:-0 - server}"
  done
  echo "."
  sleep 2
done
