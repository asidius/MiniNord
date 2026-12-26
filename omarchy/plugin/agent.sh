#!/bin/sh
# Mini's link to the Claude and Gemini CLIs that Omarchy sets up. Chat only.
#   agent.sh list                              default agent, then installed ones
#   agent.sh claude|agy <persona> <message>    reply, then the exit status on its own line
PATH="$HOME/.local/bin:$PATH"

if [ "$1" = list ]; then
  omarchy-default-agent 2>/dev/null | head -n 1 | grep . || echo -
  for a in claude agy; do command -v "$a" >/dev/null && printf '%s ' "$a"; done
  echo
  exit 0
fi

# An empty folder, so there are no project files to pick up.
dir="${XDG_CACHE_HOME:-$HOME/.cache}/mininord/chat"
mkdir -p "$dir" && cd "$dir" || exit 1

case $1 in
claude)
  # The account picked in Omarchy's agents panel.
  home=$(omarchy-agent-account-home claude 2>/dev/null)
  [ -z "$home" ] || export CLAUDE_CONFIG_DIR="$home"
  # Web search is its only tool: no files or commands, MCP servers, hooks,
  # skills or saved session.
  timeout 60 claude -p --model haiku --safe-mode --tools WebSearch --allowedTools WebSearch \
    --strict-mcp-config --disable-slash-commands --no-session-persistence \
    --system-prompt "$2 You can search the web. Do it for anything current, such as weather or news. If you need a town and weren't given one, ask. No links or source lists." -- "$3" </dev/null
  ;;
agy)
  # Gemini has no switch for tools off: plan mode makes no edits, and anything
  # that needs permission is refused because nobody can approve it.
  timeout 60 agy --mode plan --sandbox --disable-slash-commands -p "$2

$3" </dev/null
  ;;
*) exit 2 ;;
esac 2>/dev/null
printf '\n%s' "$?"
