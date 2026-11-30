#!/usr/bin/env bash
# Generates the Kotlin and Swift bindings for dunlin-ffi (phase 8c).
#
# Library mode (`--library <the built cdylib>`): the generator reads the UniFFI metadata
# out of the compiled library, so there is no `.udl` file to keep in step with the Rust
# and no chance of generating bindings for a surface the library does not have.
#
# The generator is built from `crates/dunlin-ffi` itself (`[[bin]] uniffi-bindgen`), so
# its `uniffi` version is by construction the one the library was compiled against. That
# mismatch is the classic UniFFI failure and this is how it is made impossible.
#
# Output (NOT committed; regenerate it, never edit it):
#   target/bindings/kotlin/uniffi/dunlin_ffi/dunlin_ffi.kt
#   target/bindings/swift/dunlin_ffi.swift + dunlin_ffiFFI.h + dunlin_ffiFFI.modulemap
#
# Usage: scripts/gen-bindings.sh
# Must run inside the devShell (direnv exec . scripts/gen-bindings.sh).

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
LIB="$ROOT/target/debug/libdunlin_ffi.so"
OUT="$ROOT/target/bindings"

# The host cdylib is what the metadata is read from; it is also what the JVM smoke test
# loads through JNA, so a debug build is the right one to use here.
cargo build -p dunlin-ffi
cargo build -p dunlin-ffi --bin uniffi-bindgen

if [ ! -f "$LIB" ]; then
    echo "FAIL: $LIB was not built"
    exit 1
fi

rm -rf "$OUT"
mkdir -p "$OUT/kotlin" "$OUT/swift"

cargo run -q -p dunlin-ffi --bin uniffi-bindgen -- \
    generate --library "$LIB" --language kotlin --out-dir "$OUT/kotlin"
cargo run -q -p dunlin-ffi --bin uniffi-bindgen -- \
    generate --library "$LIB" --language swift --out-dir "$OUT/swift"

echo
echo "generated:"
find "$OUT" -type f | sort | while read -r file; do
    printf '  %-6s %s\n' "$(wc -l <"$file") lines" "${file#"$ROOT"/}"
done
