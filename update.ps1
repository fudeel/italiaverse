# Rebuild the game and replace Garibaldi.exe in this folder.
# Run it after pulling new code:  powershell -ExecutionPolicy Bypass -File update.ps1
# Close the game first: Windows cannot replace a running executable. Saves stay untouched.
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot

if (Get-Process -Name Garibaldi -ErrorAction SilentlyContinue) {
    throw 'The game is running. Close its console window, then run this script again.'
}

Write-Host 'Building the browser client...'
cargo build --locked --release --lib --target wasm32-unknown-unknown --target-dir target
if ($LASTEXITCODE -ne 0) { throw 'The browser client did not build.' }

Write-Host 'Building the game executable...'
cargo build --locked --release --features portable --bin Garibaldi --target-dir target
if ($LASTEXITCODE -ne 0) { throw 'The game executable did not build.' }

Copy-Item -LiteralPath target/release/Garibaldi.exe -Destination Garibaldi.exe -Force
Write-Host 'Garibaldi.exe is up to date. Start it, and press Ctrl+F5 in the browser if the old look remains.'
