"""Make one self-building Linux file, even on a Windows machine without a cross-linker."""
from pathlib import Path
import hashlib
import io
import os
import subprocess
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
WASM = Path("target/wasm32-unknown-unknown/release/versalis.wasm")
OUTPUT = Path("ItaliaVersalis-linux.run")

def build():
    subprocess.run(["cargo", "build", "--release", "--lib", "--locked", "--target",
                    "wasm32-unknown-unknown", "--target-dir", "target"], check=True)
    with tempfile.TemporaryDirectory(dir="target") as folder:
        vendor = Path(folder) / "vendor"
        subprocess.run(["cargo", "vendor", "--locked", "--versioned-dirs", str(vendor)],
                       check=True, stdout=subprocess.DEVNULL)
        payload = Path(folder) / "host.tar.gz"
        with tarfile.open(payload, "w:gz", compresslevel=5) as archive:
            # Whitelist source files. No saves, environment, compiler caches or credentials.
            files = [Path("Cargo.toml"), Path("Cargo.lock"), WASM, Path("README.md")]
            for pattern in ("src/**/*.rs", "migrations/*.sql", "web/*.css", "web/*.html", "web/*.js",
                            "web/*.webp", "web/*.ttf", "web/*OFL.txt", "data/*.json", "data/*.csv"):
                files.extend(sorted(ROOT.glob(pattern)))
            files.extend(Path("web") / f for f in ("landscape.png", "meadow.png", "relief.png"))
            for path in files:
                if path.is_symlink() or not path.is_file():
                    raise ValueError(f"Unexpected build input: {path}")
                archive.add(path, path.resolve().relative_to(ROOT).as_posix(), recursive=False)
            archive.add(vendor, "vendor")
            config = b'[source.crates-io]\nreplace-with = "vendored"\n[source.vendored]\ndirectory = "vendor"\n'
            info = tarfile.TarInfo(".cargo/config.toml")
            info.size = len(config)
            archive.addfile(info, io.BytesIO(config))
        digest = hashlib.sha256(payload.read_bytes()).hexdigest()
        header = Path("scripts/linux-launcher.sh").read_text(encoding="utf-8").rstrip() + "\n"
        header = header.replace("@SHA256@", digest).replace("@START@", str(header.count("\n")+1))
        staged = Path(folder) / OUTPUT
        staged.write_bytes(header.encode() + payload.read_bytes())
        staged.chmod(0o755)
        staged.replace(OUTPUT)
        print(f"Built {OUTPUT} ({OUTPUT.stat().st_size:,} bytes)")

if __name__ == "__main__":
    build()
