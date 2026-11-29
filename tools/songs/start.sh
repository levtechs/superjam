#!/bin/sh
# Starts one song-writing agent in its own session folder.
# usage: start.sh NAME MODEL IDEA_FILE [EXTRA_FILE]
set -e
NAME="$1"; MODEL="$2"; IDEA="$3"; EXTRA="${4:-/dev/null}"
HERE="$(cd "$(dirname "$0")" && pwd)"
RUN="$HOME/Library/Application Support/superjam/songs/$NAME"
mkdir -p "$RUN/session" "$RUN/out"
printf '#!/bin/sh\nexport SJ_SESSION="%s/session"\nexport SJ_AS=agent\nexec "%s/Library/Application Support/superjam/bin/sj-songs" "$@"\n' "$RUN" "$HOME" > "$RUN/sj"
chmod +x "$RUN/sj"
python3 - "$HERE/brief.md" "$IDEA" "$EXTRA" > "$RUN/brief.md" <<'PY'
import sys
b=open(sys.argv[1]).read()
print(b.replace("{IDEA}",open(sys.argv[2]).read().strip()).replace("{EXTRA}",open(sys.argv[3]).read().strip()))
PY
exec "$HOME/.claude/skills/opencode-subagents/oc.sh" -m "$MODEL" -a build -t "song $NAME" -C "$RUN" -T 6000 --hide "Read the file brief.md in your working folder and do exactly what it says, from start to finish."
