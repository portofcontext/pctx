#!/bin/sh
# A minimal MCP stdio server for scripts/smoke-binary.sh, with one tool, `ping`, that returns
# "pong". It uses only shell builtins, because pctx starts it with an empty environment (no PATH).
# It expects compact JSON, one message per line, as pctx sends it.

field() { # field <line> <name>: the raw value of "name": in a line of compact JSON
  value=${1#*\""$2"\":}
  value=${value%%[,\}]*}
  printf '%s' "$value"
}

while IFS= read -r line; do
  case "$line" in
    *'"method":"initialize"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":%s,"capabilities":{"tools":{}},"serverInfo":{"name":"smoke","version":"0.0.0"}}}\n' \
        "$(field "$line" id)" "$(field "$line" protocolVersion)"
      ;;
    *'"method":"tools/list"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"tools":[{"name":"ping","description":"Returns pong","inputSchema":{"type":"object","properties":{}}}]}}\n' \
        "$(field "$line" id)"
      ;;
    *'"method":"tools/call"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"pong"}]}}\n' \
        "$(field "$line" id)"
      ;;
    *'"method":"ping"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{}}\n' "$(field "$line" id)"
      ;;
  esac
done
