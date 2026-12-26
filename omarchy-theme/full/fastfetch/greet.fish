# Mini says hello in a new terminal. Delete this file to stop her.
if status is-interactive; and isatty stdout; and test -n "$WAYLAND_DISPLAY"; and not set -q MININORD_GREETED; and command -q fastfetch
    set -gx MININORD_GREETED 1
    # Only where she fits.
    if test "$COLUMNS" -ge 80; and test "$LINES" -ge 24
        fastfetch
    end
end
