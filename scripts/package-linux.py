"""Build the one Linux file of the game: website, games, administration and database.

It is linked statically, so a server needs neither Rust, a compiler nor any library, whatever
its distribution and age. Run this on Linux, Windows or a Mac with Rust and Python:

    python scripts/package-linux.py          for the usual servers (x86-64)
    python scripts/package-linux.py --arm    for ARM servers (aarch64)
"""
from pathlib import Path
import os
import shutil
import subprocess
import sys
import venv

ROOT = Path(__file__).resolve().parents[1]
# Zig is the C compiler and linker for the bundled SQLite. It comes from PyPI like any package.
TOOLS = ["ziglang==0.16.0", "cargo-zigbuild==0.25.0"]
FOLDER = ROOT / "target" / "linux-tools"

def run(*command, **options):
    subprocess.run([str(part) for part in command], check=True, cwd=ROOT, **options)

def tools():
    """The cross-compiler, in a folder of its own below target."""
    programs = FOLDER / ("Scripts" if os.name == "nt" else "bin")
    python = programs / ("python.exe" if os.name == "nt" else "python")
    ready = FOLDER / "ready.txt"
    wanted = "\n".join(TOOLS)
    if not ready.is_file() or ready.read_text() != wanted:
        venv.create(FOLDER, with_pip=True, clear=True)
        run(python, "-m", "pip", "install", "--quiet", "--disable-pip-version-check", *TOOLS)
        ready.write_text(wanted)
    return {**os.environ, "PATH": f"{programs}{os.pathsep}{os.environ['PATH']}"}

def build(arm):
    target = ("aarch64" if arm else "x86_64") + "-unknown-linux-musl"
    output = ROOT / ("risorgimento-linux-arm.run" if arm else "risorgimento-linux.run")
    if shutil.which("rustup"):
        run("rustup", "target", "add", "wasm32-unknown-unknown", target)
    run("cargo", "build", "--locked", "--release", "--lib", "--target", "wasm32-unknown-unknown",
        "--target-dir", "target")
    run("cargo", "zigbuild", "--locked", "--release", "--features", "portable", "--bin", "risorgimento",
        "--target", target, "--target-dir", "target", env=tools())
    # Replace the file in one step. A server that runs the old one keeps running.
    staged = output.with_suffix(".new")
    shutil.copyfile(ROOT / "target" / target / "release" / "risorgimento", staged)
    staged.chmod(0o755)
    staged.replace(output)
    print(f"Built {output.name} ({output.stat().st_size:,} bytes)")

if __name__ == "__main__":
    build("--arm" in sys.argv[1:])
