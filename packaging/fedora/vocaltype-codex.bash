# Source in interactive Bash. Keep scripts and existing multiplexers unchanged.
if [[ $- == *i* ]]; then
    codex() {
        if [[ -t 0 && -t 1 && -n ${KONSOLE_VERSION:-} && -z ${TMUX:-} &&
              -x "$HOME/.local/bin/vocaltype-prompt" ]]; then
            case "${1:-}" in
                ""|resume|fork)
                    "$HOME/.local/bin/vocaltype-prompt" "$@"
                    return $?
                    ;;
            esac
        fi
        command codex "$@"
    }
fi
