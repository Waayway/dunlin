#!/usr/bin/env bash
# Writes dunlin-build-report.txt: one file the owner can paste into Discord after a build
# on his Mac (or on Linux). It is deliberately boring and deliberately short.
#
#   ./scripts/build-report.sh            # cargo check -p dunlin
#   ./scripts/build-report.sh --release  # the full release build instead
#
# What goes in: OS and version, architecture, rustc/cargo versions, the installed target
# list, whether the build succeeded, and — when it did not — the first 80 lines of the
# FIRST error plus the last 20 lines of the output.
#
# What deliberately does NOT go in: no environment dump, no `$HOME`, no tokens, no
# keychain contents, no account name, no file paths beyond the repository's own. `uname -a`
# does include the machine's hostname, so the one line it is on is noted as such.

set -uo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

mode="check"
[ "${1:-}" = "--release" ] && mode="release"

report="$root/dunlin-build-report.txt"
log="$(mktemp)"
trap 'rm -f "$log"' EXIT

{
    echo "Dunlin build report"
    echo "mode: $mode"
    echo
    echo "--- machine ---"
    echo "uname (contains this machine's hostname): $(uname -a)"
    if [ "$(uname -s)" = "Darwin" ]; then
        echo "macOS: $(sw_vers -productVersion 2>/dev/null) (build $(sw_vers -buildVersion 2>/dev/null))"
        echo "arch: $(uname -m)"
        echo "xcode CLT: $(xcode-select -p 2>/dev/null || echo 'not installed')"
    else
        echo "arch: $(uname -m)"
    fi
    echo
    echo "--- toolchain ---"
    echo "rustc: $(rustc --version 2>/dev/null || echo 'not found')"
    echo "cargo: $(cargo --version 2>/dev/null || echo 'not found')"
    if command -v rustup >/dev/null 2>&1; then
        echo "rustup: $(rustup --version 2>/dev/null | head -1)"
        echo "installed targets:"
        rustup target list --installed 2>/dev/null | sed 's/^/  /'
    else
        echo "rustup: not installed (a nix/distro toolchain)"
    fi
    echo
    echo "--- git ---"
    echo "commit: $(git rev-parse --short HEAD 2>/dev/null || echo unknown)"
    echo "branch: $(git rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)"
    echo "dirty files: $(git status --porcelain 2>/dev/null | wc -l | tr -d ' ')"
    echo
} >"$report"

if [ "$mode" = "release" ]; then
    command=(cargo build --release -p dunlin)
else
    command=(cargo check -p dunlin --all-targets)
fi

echo "--- ${command[*]} ---" >>"$report"
echo "running: ${command[*]}"
start="$(date +%s)"
"${command[@]}" >"$log" 2>&1
status=$?
elapsed=$(($(date +%s) - start))

{
    echo "exit status: $status after ${elapsed}s"
    echo
    if [ "$status" -eq 0 ]; then
        echo "RESULT: SUCCESS"
        echo
        echo "last 20 lines:"
        tail -20 "$log"
    else
        echo "RESULT: FAILED"
        echo
        first="$(grep -n -m1 -E '^error' "$log" | cut -d: -f1)"
        if [ -n "$first" ]; then
            echo "first error, from line $first (80 lines):"
            tail -n "+$first" "$log" | head -80
        else
            echo "no line starting with 'error'; first 80 lines of the output:"
            head -80 "$log"
        fi
        echo
        echo "last 20 lines:"
        tail -20 "$log"
    fi
} >>"$report"

echo
echo "wrote $report ($(wc -l <"$report" | tr -d ' ') lines)"
if [ "$status" -eq 0 ]; then
    echo "the build succeeded; paste the file anyway so the versions are on record"
else
    echo "the build FAILED; paste the whole file"
fi
exit "$status"
