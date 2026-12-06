#!/bin/sh
# The project's runner: it runs one gate, times it and says what it took.
#
# Usage: sh gdd/check.sh <gate id> -- <command> [<argument>...]
#
# The command runs as it is, with its own output and its own exit code. The last line is the
# runner's, and the seconds of a gate in the log come from it:
#   gdd-check {"gate":"<gate id>","seconds":<whole seconds>,"exit":<exit code>}
#
# Existing plans can keep using this runner. Changing it changes the blueprint.
# The layer can time a gate that calls its tool directly.
# Exit code: the command's own, or 2 when it is called wrong.
if [ "$#" -lt 3 ] || [ "$2" != "--" ]; then
  echo "usage: sh gdd/check.sh <gate id> -- <command> [<argument>...]" >&2
  exit 2
fi
id="$1"
shift 2
start="$(date +%s)"
"$@"
code="$?"
end="$(date +%s)"
printf 'gdd-check {"gate":"%s","seconds":%s,"exit":%s}\n' "$id" "$((end - start))" "$code"
exit "$code"
