#!/bin/sh
# Native Linux release, with the same embedded assets and client as update.ps1.
set -eu
cd "$(dirname "$0")"
cargo build --locked --release --lib --target wasm32-unknown-unknown --target-dir target
cargo build --locked --release --features portable --bin Garibaldi --target-dir target
install -m 755 target/release/Garibaldi ./Garibaldi.new
mv -f ./Garibaldi.new ./Garibaldi
printf '%s\n' 'Ready. Run ./Garibaldi to start the game.'
