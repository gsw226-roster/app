#!/bin/sh
# Measures roster's background cost for a while (default 300 s):
# - CPU time of roster itself (`ps -o time`)
# - child processes it starts, by name, and their CPU time as last seen (ps sampling every 0.2 s:
#   very short children like `ps` are undercounted and child CPU is a lower bound)
# - idle wakeups per second and power, averaged over `top` samples
# Exact Paseo call counts need a wrapper as `paseoBin` in config.json (restart roster after), e.g.
#   #!/bin/sh
#   echo "call $1" >> /tmp/calls.log
#   exec /usr/bin/time -p -a -o /tmp/calls.log /Applications/Paseo.app/Contents/Resources/bin/paseo "$@"
# then count `call` lines and sum the `user`/`sys` lines.
# Usage: scripts/measure-energy.sh [seconds] [pid]
# Prints a summary only; no session data is read.
set -eu

DUR=${1:-300}
PID=${2:-$(pgrep -f '/Applications/roster.app/Contents/MacOS/roster$' | head -n 1 || true)}
[ -n "$PID" ] || { echo "roster is not running" >&2; exit 1; }
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

# ps time is [[h:]m]m:ss.cc -> seconds
secs() { awk -v t="$1" 'BEGIN { n = split(t, a, ":"); s = 0; for (i = 1; i <= n; i++) s = s * 60 + a[i]; printf "%.2f", s }'; }

self0=$(secs "$(ps -o time= -p "$PID")")

STEP=5
top -l $((DUR / STEP + 1)) -s "$STEP" -pid "$PID" -stats pid,cpu,idlew,power > "$TMP/top" 2>/dev/null &
TOP=$!

end=$(($(date +%s) + DUR))
while [ "$(date +%s)" -lt "$end" ]; do
  # Descendants of PID: "pid<TAB>cputime<TAB>comm" for every process whose ancestor chain reaches PID.
  ps -axo pid=,ppid=,time=,comm= | awk -v root="$PID" '
    { pid = $1; pp[pid] = $2; tm[pid] = $3; $1 = ""; $2 = ""; $3 = ""; sub(/^   /, ""); cm[pid] = $0 }
    END { for (p in pp) { q = pp[p]; while (q > 1) { if (q == root) { print p "\t" tm[p] "\t" cm[p]; break } q = pp[q] } } }' >> "$TMP/kids"
  sleep 0.2
done
wait "$TOP" 2>/dev/null || true

self1=$(secs "$(ps -o time= -p "$PID")")

echo "duration_s=$DUR pid=$PID"
awk -v a="$self0" -v b="$self1" 'BEGIN { printf "cpu_self_s=%.2f\n", b - a }'
echo "children (distinct pids, cpu as last seen):"
touch "$TMP/kids"
awk -F'\t' '
  { n = split($2, a, ":"); t = 0; for (i = 1; i <= n; i++) t = t * 60 + a[i]
    c = $3; gsub(/^\(|\)$/, "", c); k = split(c, b, "/"); name[$1] = b[k]; if (t > cpu[$1]) cpu[$1] = t; seen[$1] = 1 }
  END { for (p in seen) { cnt[name[p]]++; sum[name[p]] += cpu[p]; total += cpu[p] }
        for (k in cnt) printf "  %5d  %8.2f s  %s\n", cnt[k], sum[k], k
        printf "cpu_children_s=%.2f\n", total }' "$TMP/kids"
# IDLEW is cumulative; CPU and POWER of the first sample cover the whole lifetime, so skip it.
awk -v pid="$PID" '$1 == pid { gsub(/\+/, "", $3); n++; if (n == 1) w0 = $3; else { cpu += $2; pw += $4; w1 = $3; m++ } }
  END { if (m) printf "top_samples=%d avg_cpu_pct=%.2f idle_wakeups_per_s=%.2f avg_power=%.2f\n", m, cpu / m, (w1 - w0) / (m * '"$STEP"'), pw / m }' "$TMP/top"
