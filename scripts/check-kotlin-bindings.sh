#!/usr/bin/env bash
# Compiles the generated Kotlin bindings and runs a JVM smoke test against the HOST
# libdunlin_ffi.so (phase 8c).
#
# This is the strongest check available without a phone: it proves the generated Kotlin
# *compiles* against JNA and kotlinx-coroutines, and that the whole UniFFI round trip
# (constructor, suspend fun, records, enums, the error enum, the callback interface)
# really works over the C ABI — not on Android, on this machine's own x86_64 library.
#
# It caught a real bug the first time it ran: a record named `Library` shadowed
# `com.sun.jna.Library` inside the generated file and the bindings did not compile at
# all. Nothing but compiling them would have found that.
#
# Needs network the first time: two jars from Maven Central (JNA and
# kotlinx-coroutines), cached in target/kotlin-check/jars afterwards. `kotlinc` and the
# JDK come from the devShell, and the JDK must come from the same nixpkgs as the Rust
# toolchain — an older one runs against an older glibc than the library was linked with
# and JNA cannot load it.
#
# Usage: direnv exec . scripts/check-kotlin-bindings.sh

set -euo pipefail

JNA_VERSION=5.17.0
COROUTINES_VERSION=1.10.2
MAVEN=https://repo1.maven.org/maven2

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORK="$ROOT/target/kotlin-check"
JARS="$WORK/jars"
BINDINGS="$ROOT/target/bindings/kotlin/uniffi/dunlin_ffi/dunlin_ffi.kt"

for tool in kotlinc java; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "FAIL: $tool is not on PATH — are you inside the devShell? (direnv exec . ...)"
        exit 1
    fi
done

"$ROOT/scripts/gen-bindings.sh" >/dev/null
if [ ! -f "$BINDINGS" ]; then
    echo "FAIL: $BINDINGS was not generated"
    exit 1
fi

mkdir -p "$JARS"
fetch() {
    local url="$1" name="$2"
    if [ ! -f "$JARS/$name" ]; then
        echo "fetching $name"
        curl -sSL -o "$JARS/$name" "$url"
    fi
}
fetch "$MAVEN/net/java/dev/jna/jna/$JNA_VERSION/jna-$JNA_VERSION.jar" "jna.jar"
fetch "$MAVEN/org/jetbrains/kotlinx/kotlinx-coroutines-core-jvm/$COROUTINES_VERSION/kotlinx-coroutines-core-jvm-$COROUTINES_VERSION.jar" "coroutines.jar"

# kotlinc ships its own stdlib; `java` needs it on the classpath explicitly.
STDLIB="$(dirname "$(readlink -f "$(command -v kotlinc)")")/../lib/kotlin-stdlib.jar"
DEPS="$JARS/jna.jar:$JARS/coroutines.jar"

rm -rf "$WORK/classes" "$WORK/smoke"
echo "compiling the generated bindings ($(wc -l <"$BINDINGS") lines)"
kotlinc -nowarn -classpath "$DEPS" -d "$WORK/classes" "$BINDINGS"

echo "compiling the smoke test"
kotlinc -nowarn -classpath "$DEPS:$WORK/classes" -d "$WORK/smoke" \
    "$ROOT/crates/dunlin-ffi/kotlin/Smoke.kt"

echo "running it against target/debug/libdunlin_ffi.so"
java -cp "$STDLIB:$DEPS:$WORK/classes:$WORK/smoke" \
    -Djna.library.path="$ROOT/target/debug" SmokeKt
