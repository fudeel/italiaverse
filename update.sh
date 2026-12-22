#!/bin/sh
# Native Linux release, with the same embedded assets and client as update.ps1.
set -eu
cd "$(dirname "$0")"
cargo build --locked --release --lib --target wasm32-unknown-unknown --target-dir target
cargo build --locked --release --features portable --bin italiaversalis --target-dir target
install -m 755 target/release/italiaversalis ./ItaliaVersalis.new
mv -f ./ItaliaVersalis.new ./ItaliaVersalis
printf '%s\n' 'Ready. Run ./ItaliaVersalis to start the game.'
