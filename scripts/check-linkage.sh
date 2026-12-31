#!/usr/bin/env bash
# Checks what a built pctx binary depends on at run time:
# - the Go checker is linked in;
# - it links only system libraries;
# - Linux glibc builds need at most glibc 2.28, musl builds are fully static, and macOS builds
#   need at most MACOSX_DEPLOYMENT_TARGET (set in .cargo/config.toml).
#
# Usage: scripts/check-linkage.sh <target-triple> <path-to-pctx>
set -euo pipefail

target="$1"
bin="$2"
echo "size: $(wc -c < "$bin") bytes"

if ! grep -aq 'microsoft/typescript-go' "$bin"; then
  echo "error: the Go checker isn't linked in"
  exit 1
fi

case "$target" in
  *-apple-darwin)
    otool -L "$bin"
    if otool -L "$bin" | tail -n +2 | grep -vE '^[[:space:]]+(/usr/lib/|/System/Library/)'; then
      echo "error: links a non-system library"
      exit 1
    fi
    expected="$(sed -n 's/^MACOSX_DEPLOYMENT_TARGET = "\(.*\)"/\1/p' "$(dirname "$0")/../.cargo/config.toml")"
    minos="$(otool -l "$bin" | awk '$1 == "minos" { print $2 }')"
    echo "minimum macOS: $minos"
    if [ "$minos" != "$expected" ]; then
      echo "error: expected minimum macOS $expected"
      exit 1
    fi
    ;;
  *-linux-gnu)
    ldd "$bin"
    if ldd "$bin" | grep -vE '(linux-vdso|ld-linux[a-z0-9_-]*|lib(c|m|dl|rt|pthread|resolv|gcc_s))\.so'; then
      echo "error: links a non-system library"
      exit 1
    fi
    highest="$(objdump -T "$bin" | grep -oE 'GLIBC_[0-9.]+' | sort -Vu | tail -1)"
    echo "highest glibc symbol version: $highest"
    if [ "$(printf '%s\nGLIBC_2.28\n' "$highest" | sort -V | tail -1)" != GLIBC_2.28 ]; then
      echo "error: needs a glibc newer than 2.28"
      exit 1
    fi
    ;;
  *-linux-musl)
    readelf -d "$bin"
    if readelf -d "$bin" | grep NEEDED; then
      echo "error: not statically linked"
      exit 1
    fi
    ;;
  *-windows-msvc)
    dumpbin="$(ls "/c/Program Files/Microsoft Visual Studio/"*/*/VC/Tools/MSVC/*/bin/Hostx64/x64/dumpbin.exe | tail -1)"
    "$dumpbin" -nologo -dependents "$bin"
    dlls="$("$dumpbin" -nologo -dependents "$bin" | tr -d '\r' | grep -oiE '^ +[^ ]+\.dll$' | tr -d ' ')"
    test -n "$dlls"
    # Windows system DLLs only: no vcruntime (the C runtime is linked statically) or MinGW DLLs.
    if grep -viE '^(kernel32|ntdll|ws2_32|advapi32|bcrypt|bcryptprimitives|crypt32|secur32|userenv|winmm|ole32|oleaut32|shell32|user32|iphlpapi|dbghelp|api-ms-win-[a-z0-9-]+)\.dll$' <<< "$dlls"; then
      echo "error: links a non-system library"
      exit 1
    fi
    ;;
  *)
    echo "error: no linkage check for $target"
    exit 1
    ;;
esac
echo "ok: $target"
