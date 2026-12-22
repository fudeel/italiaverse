#!/bin/sh
# Generated bundle. Requires Cargo, a C compiler and OpenSSL headers on first run.
set -eu
umask 077
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
self="$here/$(basename -- "$0")"
cd "$here"
build="@SHA256@"
if [ ! -x ./ItaliaVersalis ] || [ "$(cat .iv-linux-version 2>/dev/null || true)" != "$build" ]; then
    command -v cargo >/dev/null || { echo "Install Rust with Cargo to build the host on first launch." >&2; exit 1; }
    echo "Building ItaliaVersalis for this Linux host (offline)..."
    work=$(mktemp -d "$here/.iv-build.XXXXXXXX")
    cleanup() {
        case "$work" in "$here"/.iv-build.????????) rm -rf -- "$work";; esac
    }
    trap cleanup EXIT
    trap 'exit 1' INT TERM
    tail -n +@START@ "$self" > "$work/host.tar.gz"
    printf '%s  %s\n' "$build" "$work/host.tar.gz" | sha256sum -c -
    tar -xzf "$work/host.tar.gz" -C "$work"
    (cd "$work" && cargo build --offline --locked --release --features portable --bin italiaversalis --target-dir target)
    mv -f "$work/target/release/italiaversalis" ./ItaliaVersalis
    printf '%s\n' "$build" > .iv-linux-version
    cleanup
    trap - EXIT INT TERM
fi
exec ./ItaliaVersalis "$@"
exit 1
# __IV_PAYLOAD__
