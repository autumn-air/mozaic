typeset -g __mz_integration_dir=${${(%):-%x}:A:h}
if [[ -n ${MOZAIC_USER_ZDOTDIR+set} ]]; then
  ZDOTDIR=$MOZAIC_USER_ZDOTDIR
else
  unset ZDOTDIR
fi
unset MOZAIC_USER_ZDOTDIR
if [[ -r ${ZDOTDIR:-$HOME}/.zshenv ]]; then
  source ${ZDOTDIR:-$HOME}/.zshenv
fi
if [[ -o interactive ]]; then
  source $__mz_integration_dir/mozaic-integration.zsh
fi
