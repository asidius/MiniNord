# Mini says hello in a new terminal (bash and zsh). Delete this file to stop her.
case $- in *i*) ;; *) return 0 ;; esac
[ -t 1 ] && [ -n "${WAYLAND_DISPLAY-}" ] && [ -z "${MININORD_GREETED-}" ] || return 0
command -v fastfetch >/dev/null || return 0
export MININORD_GREETED=1
_mn=$(stty size 2>/dev/null)
# Only where she fits.
if [ "${_mn#* }" -ge 70 ] 2>/dev/null && [ "${_mn% *}" -ge 18 ]; then
  # Her picture needs a terminal that draws images.
  case $TERM in
    *kitty*|*ghostty*) fastfetch ;;
    foot*) fastfetch --logo-type sixel ;;
    *) fastfetch --logo-type none ;;
  esac
fi
unset _mn
