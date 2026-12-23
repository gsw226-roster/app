#!/bin/sh
# Copies crew/*.md into ~/.claude/agents/roster, like the app's install screen:
# a file that differs is backed up next to it first. Run after every change to crew/.
set -eu
src="$(cd "$(dirname "$0")/.." && pwd)/crew"
dst="$HOME/.claude/agents/roster"
stamp=$(date -u +%Y%m%d-%H%M%SZ)
mkdir -p "$dst"
for f in "$src"/*.md; do
  t="$dst/$(basename "$f")"
  if cmp -s "$f" "$t"; then continue; fi
  if [ -f "$t" ]; then cp -p "$t" "$t.before-roster-$stamp"; fi
  cp "$f" "$t"
  echo "updated $(basename "$f")"
done
