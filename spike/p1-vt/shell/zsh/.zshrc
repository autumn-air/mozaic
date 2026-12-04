__mz_escape() {
  local text=$1
  text=${text//\\/\\x5c}
  text=${text//;/\\x3b}
  text=${text//$'\n'/\\x0a}
  print -rn -- "$text"
}

__mz_precmd() {
  local exit_code=$?
  if [[ -n $__mz_running ]]; then
    printf '\e]133;D;%s\a' "$exit_code"
    __mz_running=
  fi
  printf '\e]7;file://%s%s\a' "$HOST" "$PWD"
}

__mz_preexec() {
  __mz_running=1
  printf '\e]633;E;%s\a' "$(__mz_escape "$1")"
  printf '\e]133;C\a'
}

autoload -Uz add-zsh-hook
add-zsh-hook precmd __mz_precmd
add-zsh-hook preexec __mz_preexec

PROMPT_EOL_MARK=''
PS1=$'%{\e]133;A\a%}mz %~ %# %{\e]133;B\a%}'
