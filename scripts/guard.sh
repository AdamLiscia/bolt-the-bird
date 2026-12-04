#!/usr/bin/env bash
# Runs a command with a wall-clock limit and a memory cap over its whole process tree.
#
#     scripts/guard.sh <seconds> <max-MB> -- <command...>
#
# With GUARD_ACTIVE_TIME=1 the time limit counts only seconds in which the command isn't stopped
# (SIGSTOP, e.g. the desktop farm pausing while Adam games), so a long pause doesn't use it up.
#
# Kills everything the command started, and exits 124 (time) or 125 (memory), when either limit
# is passed. On 2026-11-05 an engine loop that never ended grew two fuzz runs to ~42 GB each and
# took down a 16 GB laptop; long engine runs go through this.
#
# For a Bolt service (BOLT_PORT and BOLT_KEY set, as serve_set.sh does) the time limit waits while any
# game is in play (GET /health games_active > 0), checked every 30 s, up to GUARD_HARD_S (default twice
# the limit) for a wedged process: on 2026-12-04 the 12-hour limit killed a practice game mid-turn. The
# key goes to curl on stdin (-K -), never on a command line.
set -u
if [ $# -lt 4 ] || [ "$3" != "--" ]; then
  echo "usage: $0 <seconds> <max-MB> -- <command...>" >&2
  exit 2
fi
limit_s=$1
limit_kb=$(($2 * 1024))
shift 3

"$@" &
root=$!

# The command and every process under it.
tree() {
  ps -A -o pid=,ppid= | awk -v root="$root" '
    { parent[$1] = $2 }
    END {
      keep[root] = 1
      changed = 1
      while (changed) {
        changed = 0
        for (p in parent) if (!(p in keep) && (parent[p] in keep)) { keep[p] = 1; changed = 1 }
      }
      for (p in keep) print p
    }'
}

kill_tree() {
  pids=$(tree)
  # shellcheck disable=SC2086
  kill -TERM $pids 2>/dev/null
  # A service archives its games on SIGTERM: give it a few seconds before KILL.
  for _ in 1 2 3 4 5; do
    # shellcheck disable=SC2086
    kill -0 "$root" 2>/dev/null || break
    sleep 1
  done
  # shellcheck disable=SC2086
  kill -KILL $pids 2>/dev/null
}

# Stopping the guard (kill, Ctrl-C) stops everything it started: otherwise the command lives on
# without its limits (2026-11-23: a stopped guard left the Bolt service holding its port).
# A stop signal first asks the command alone to stop (SIGTERM) and gives it GUARD_GRACE seconds (default 1) to
# exit on its own: a farm job saves a checkpoint to S3 then. Whatever is still running after that is killed.
graceful_stop() {
  kill -TERM "$root" 2>/dev/null
  waited=0
  while kill -0 "$root" 2>/dev/null && [ "$waited" -lt "${GUARD_GRACE:-1}" ]; do
    sleep 1
    waited=$((waited + 1))
  done
  kill_tree
}
trap 'graceful_stop; exit 143' TERM INT HUP

# How many games the service has in play; empty if it doesn't answer.
games_active() {
  printf 'header = "X-Bolt-Key: %s"\n' "${BOLT_KEY:-}" |
    curl -s -m 5 -K - "http://127.0.0.1:${BOLT_PORT}/health" 2>/dev/null |
    sed -n 's/.*"games_active": *\([0-9]*\).*/\1/p'
}
hard_s=${GUARD_HARD_S:-$((limit_s * 2))}
next_check=0
deferred=0

start=$(date +%s)
active=0
while kill -0 "$root" 2>/dev/null; do
  pids=$(tree | paste -sd, -)
  rss=$(ps -o rss= -p "$pids" 2>/dev/null | awk '{s += $1} END {print s + 0}')
  if [ "$rss" -gt "$limit_kb" ]; then
    echo "guard: memory over $(($limit_kb / 1024)) MB ($(($rss / 1024)) MB); killed" >&2
    kill_tree
    exit 125
  fi
  if [ "${GUARD_ACTIVE_TIME:-0}" = 1 ]; then
    case "$(ps -o stat= -p "$root" 2>/dev/null)" in
      T*) ;;  # stopped: this second doesn't count
      *) active=$((active + 1)) ;;
    esac
    used=$active
  else
    used=$(($(date +%s) - start))
  fi
  if [ "$used" -ge "$limit_s" ] && [ -n "${BOLT_PORT:-}" ] && [ "$used" -lt "$hard_s" ]; then
    now=$(date +%s)
    if [ "$now" -lt "$next_check" ]; then
      sleep 1
      continue
    fi
    next_check=$((now + ${GUARD_CHECK_S:-30}))
    n=$(games_active)
    if [ -n "$n" ] && [ "$n" -gt 0 ]; then
      [ "$deferred" = 0 ] && echo "guard: over $limit_s s with $n game(s) in play; waiting for them" >&2
      deferred=1
      sleep 1
      continue
    fi
  fi
  if [ "$used" -ge "$limit_s" ]; then
    echo "guard: over $limit_s s; killed" >&2
    kill_tree
    exit 124
  fi
  sleep 1
done
wait "$root"
