#!/usr/bin/env bash
# Runs a built pctx binary with an empty environment (no Go, nothing else on PATH) and checks
# that it runs a script that calls a tool, and rejects a type error. The Go checker is linked
# in; this proves the binary needs neither Go nor anything else from the build machine at run
# time.
#
# Usage: scripts/smoke-binary.sh <path-to-pctx>
set -euo pipefail

bin="$1"
dir="$(mktemp -d)"
trap 'rm -rf "$dir"' EXIT

# pctx needs an upstream server; it starts this one with the same empty environment, so both
# paths must be absolute (and native paths on Windows).
sh="$(command -v sh)"
server="$(cd "$(dirname "$0")" && pwd)/smoke-mcp-server.sh"
if command -v cygpath > /dev/null; then
  sh="$(cygpath -m "$sh")"
  server="$(cygpath -m "$server")"
fi
printf '{"name": "smoke", "version": "0.1.0", "servers": [{"name": "smoke", "command": "%s", "args": ["%s"]}]}\n' \
  "$sh" "$server" > "$dir/pctx.json"

call() {
  printf '{"jsonrpc":"2.0","id":%s,"method":"tools/call","params":{"name":"execute_typescript","arguments":{"code":"%s"}}}\n' "$1" "$2"
}

# Send the requests, then keep stdin open until both answers are in (at most 60 s). Reading
# out.jsonl while pctx writes it is the point, so:
# shellcheck disable=SC2094
{
  echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"smoke","version":"0"}}}'
  echo '{"jsonrpc":"2.0","method":"notifications/initialized"}'
  # shellcheck disable=SC2016 # the backticks are TypeScript
  call 2 'async function run() { const pong = await Smoke.ping({}); const n: number = 6 * 7; return `${pong} ${n}`; }'
  call 3 'async function run() { const n: number = \"not a number\"; return n; }'
  for _ in $(seq 60); do
    if grep -q '"id":2' "$dir/out.jsonl" 2> /dev/null && grep -q '"id":3' "$dir/out.jsonl"; then break; fi
    sleep 1
  done
} | env -i ${SYSTEMROOT:+"SYSTEMROOT=$SYSTEMROOT"} "$bin" code-mode start --stdio --config "$dir/pctx.json" \
  > "$dir/out.jsonl" 2> "$dir/err.log" || true
# Windows needs SYSTEMROOT (kept above) for sockets and random numbers.

fail() {
  echo "error: $1"
  echo "--- stdout"
  cat "$dir/out.jsonl"
  echo "--- stderr"
  cat "$dir/err.log"
  exit 1
}

answer() { grep "\"id\":$1" "$dir/out.jsonl" || true; }

grep -q 'Code Executed Successfully: true' <<< "$(answer 2)" || fail "the valid script didn't run"
grep -q 'pong 42' <<< "$(answer 2)" || fail "the valid script didn't return \"pong 42\""
grep -q 'TS2322' <<< "$(answer 3)" || fail "the type error wasn't reported"
echo "ok: with an empty environment, ran a script that calls a tool and rejected a type error"
