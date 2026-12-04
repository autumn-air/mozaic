typeset -g __mz_status=0 __mz_running= __mz_display_command= __mz_skip_history=

__mz_escape() {
  local text=$1
  text=${text//\\/\\x5c}
  text=${text//;/\\x3b}
  text=${text//$'\n'/\\x0a}
  text=${text//$'\r'/\\x0d}
  text=${text//$'\e'/\\x1b}
  text=${text//$'\a'/\\x07}
  print -rn -- "$text"
}

__mz_capture_status() {
  __mz_status=$?
}

__mz_precmd() {
  if [[ -n $__mz_running ]]; then
    printf '\e]133;D;%s\a' "$__mz_status"
    __mz_running=
  fi
  printf '\e]7;file://%s%s\a' "$HOST" "$PWD"
  if [[ $PS1 != *$'\e]133;A'* ]]; then
    PS1=$'%{\e]133;A\a%}'"$PS1"$'%{\e]133;B\a%}'
  fi
}

__mz_preexec() {
  __mz_running=1
  printf '\e]633;E;%s\a' "$(__mz_escape "${__mz_display_command:-$1}")"
  __mz_display_command=
  printf '\e]133;C\a'
}

__mz_history_filter() {
  if [[ -n $__mz_skip_history ]]; then
    __mz_skip_history=
    return 1
  fi
}

zshaddhistory_functions+=(__mz_history_filter)

__mz_install() {
  precmd_functions=(${precmd_functions:#__mz_install})
  precmd_functions=(__mz_capture_status ${precmd_functions:#__mz_*} __mz_precmd)
  preexec_functions=(${preexec_functions:#__mz_*} __mz_preexec)
  PROMPT_EOL_MARK=''
  __mz_precmd
}

precmd_functions+=(__mz_install)

__mz_accept_or_ask() {
  if [[ $BUFFER == clear ]]; then
    print -s -- "$BUFFER"
    printf '\e]6973;clear\a'
    BUFFER=
  elif [[ $BUFFER =~ '^(.*[^|])[|][[:space:]]*@[[:space:]]*(.*)$' ]]; then
    local command=$match[1] question=$match[2]
    print -s -- "$BUFFER"
    __mz_display_command=$BUFFER
    __mz_skip_history=1
    printf '\e]6973;agent-next;%s\a' "$(__mz_escape "$question")"
    BUFFER=$command
  elif [[ $BUFFER == @* ]]; then
    local question=${BUFFER#@}
    question=${question# }
    print -s -- "$BUFFER"
    printf '\e]6973;agent;%s\a' "$(__mz_escape "$question")"
    BUFFER=
  fi
  zle accept-line
}

zle -N __mz_accept_or_ask
bindkey '^M' __mz_accept_or_ask

mz() {
  case $1 in
    open)
      if [[ -z $2 || ! -f $2 ]]; then
        print -u2 "mz open: no such file: $2"
        return 1
      fi
      printf '\e]6973;open;%s\a' "$(__mz_escape "${2:A}")"
      ;;
    *)
      print -u2 "usage: mz open <file.md>"
      return 2
      ;;
  esac
}
