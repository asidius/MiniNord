# Mini says hello in a new terminal. Delete this file to stop her.
if status is-interactive; and isatty stdout; and test -n "$WAYLAND_DISPLAY"; and not set -q MININORD_GREETED; and command -q fastfetch
    set -gx MININORD_GREETED 1
    # Only where she fits.
    if test "$COLUMNS" -ge 70; and test "$LINES" -ge 18
        # Her picture needs a terminal that draws images.
        switch $TERM
            case '*kitty*' '*ghostty*'
                fastfetch
            case 'foot*'
                fastfetch --logo-type sixel
            case '*'
                fastfetch --logo-type none
        end
    end
end
