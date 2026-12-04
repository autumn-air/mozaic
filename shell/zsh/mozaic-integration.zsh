typeset -g __mz_status=0 __mz_running= __mz_wanted= __mz_display_command= __mz_piped= __mz_said= __mz_empty_input=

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
  __mz_display_command= __mz_piped= __mz_said= __mz_empty_input=1
  printf '\e]7;file://%s%s\a' "$HOST" "$PWD"
  printf '\e]6973;empty-input;1\a'
  if [[ $PS1 != *$'\e]133;A'* ]]; then
    PS1=$'%{\e]133;A\a%}'"$PS1"$'%{\e]133;B\a%}'
  fi
}

__mz_preexec() {
  __mz_running=1
  printf '\e]633;E;%s\a' "$(__mz_escape "${__mz_display_command:-$1}")"
  if [[ -n $__mz_piped ]]; then
    printf '\e]6973;piped;%s;%s;%s\a' "$(__mz_escape "$__mz_piped")" "$(__mz_escape "$1")" "$(__mz_escape "$__mz_said")"
  fi
  __mz_display_command= __mz_piped= __mz_said=
  printf '\e]133;C\a'
}

__mz_history() {
  [[ -z $__mz_piped ]]
}

__mz_want_input() {
  setopt localoptions extendedglob
  [[ -n $__mz_wanted ]] && return
  local prefix
  for prefix in ${(s::)MOZAIC_INPUT_PREFIXES-}; do
    if [[ $BUFFER == ${prefix}* || $BUFFER == *[^\|[:space:]][[:space:]]#\|[[:space:]]#${prefix}* ]]; then
      __mz_wanted=1
      printf '\e]6973;input-wanted;%s\a' "$(__mz_escape "$prefix")"
      return
    fi
  done
}

__mz_report_input() {
  if [[ -z $BUFFER ]]; then
    __mz_empty_input=1
    printf '\e]6973;empty-input;1\a'
  elif [[ -n $__mz_empty_input ]]; then
    __mz_empty_input=
    printf '\e]6973;empty-input;0\a'
  fi
}

__mz_accept_line() {
  setopt localoptions extendedglob noksharrays
  local prefix text
  if [[ $BUFFER == clear ]]; then
    print -s -- "$BUFFER"
    printf '\e]6973;clear\a'
    __mz_wanted=
    BUFFER=
  else
    for prefix in ${(s::)MOZAIC_INPUT_PREFIXES-}; do
      if [[ $BUFFER == (#b)(*[^\|[:space:]])[[:space:]]#\|[[:space:]]#${prefix}[[:space:]]#(*) ]]; then
        print -s -- "$BUFFER"
        __mz_display_command=$BUFFER
        __mz_piped=$prefix
        __mz_said=$match[2]
        BUFFER=$match[1]
        break
      elif [[ $BUFFER == ${prefix}* ]]; then
        text=${BUFFER#$prefix}
        text=${text#"${text%%[![:space:]]*}"}
        print -s -- "$BUFFER"
        if [[ -n $text ]]; then
          printf '\e]6973;input;%s;%s\a' "$(__mz_escape "$prefix")" "$(__mz_escape "$text")"
        fi
        BUFFER=
        break
      fi
    done
  fi
  zle accept-line
}

__mz_install() {
  precmd_functions=(${precmd_functions:#__mz_install})
  precmd_functions=(__mz_capture_status ${precmd_functions:#__mz_*} __mz_precmd)
  preexec_functions=(${preexec_functions:#__mz_*} __mz_preexec)
  zshaddhistory_functions=(${zshaddhistory_functions:#__mz_*} __mz_history)
  if [[ -n ${MOZAIC_BIN-} && -z ${path[(r)$MOZAIC_BIN]} ]]; then
    path+=("$MOZAIC_BIN")
  fi
  if [[ -z ${MOZAIC_KEEP_PROMPT_EOL_MARK-} ]]; then
    PROMPT_EOL_MARK=''
  fi
  autoload -Uz add-zle-hook-widget
  add-zle-hook-widget line-pre-redraw __mz_want_input
  add-zle-hook-widget line-pre-redraw __mz_report_input
  zle -N __mz_accept_line
  bindkey '^M' __mz_accept_line
  bindkey '^J' __mz_accept_line
  __mz_precmd
}

precmd_functions+=(__mz_install)
