typeset -g __mz_status=0 __mz_running=

__mz_escape() {
  local text=$1
  text=${text//\\/\\x5c}
  text=${text//;/\\x3b}
  text=${text//$'\n'/\\x0a}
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
  printf '\e]633;E;%s\a' "$(__mz_escape "$1")"
  printf '\e]133;C\a'
}

__mz_install() {
  precmd_functions=(${precmd_functions:#__mz_install})
  precmd_functions=(__mz_capture_status ${precmd_functions:#__mz_*} __mz_precmd)
  preexec_functions=(${preexec_functions:#__mz_*} __mz_preexec)
  PROMPT_EOL_MARK=''
  __mz_precmd
}

precmd_functions+=(__mz_install)
