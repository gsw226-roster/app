#!/bin/sh
# Copies crew/*.md into ~/.claude/agents/roster, like the app's install screen:
# a file that differs is backed up next to it first. A definition no longer in crew/ is
# renamed the same way, so Claude Code stops loading it. Run after every change to crew/.
# Skills kept in this repo (skills/*) are linked into ~/.claude/skills.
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
for t in "$dst"/*.md; do
  if [ ! -f "$t" ] || [ -f "$src/$(basename "$t")" ]; then continue; fi
  mv "$t" "$t.before-roster-$stamp"
  echo "retired $(basename "$t")"
done
for s in "$src"/../skills/*/; do
  s="$(cd "$s" && pwd)"
  t="$HOME/.claude/skills/$(basename "$s")"
  if [ -e "$t" ] || [ -L "$t" ]; then continue; fi
  mkdir -p "$HOME/.claude/skills"
  ln -s "$s" "$t"
  echo "linked $(basename "$s")"
done
