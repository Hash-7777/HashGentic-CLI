"""Verify pinned HashGentic data for offline speech. The product never fetches voices."""
import argparse
import hashlib
import json
import math
import struct
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

SOURCES = {
    "english-voice-pack": ("7811f20fcfb1162bb55eec7ea04337651f52402987bc2424d8c32106a1ad448b", ["english"]),
    "additional-voice-packs": ("2d2f2a7b5fe753659e421b46c950c30aa50d4f173c4944b1aaa5187a2c9ba5f9", ["en-gb", "es-es", "it-it"]),
}
BASE = "https://github.com/Hash-7777/HashGentic-CLI/releases/download/v1.2.0"


def compact(folder: Path) -> None:
    """Keep small tensors exact. Give each 64-value block its own signed byte scale."""
    constants = json.loads((folder / "model.json").read_text(encoding="utf-8"))["constants"]
    with (folder / "weights.f32").open("rb") as source, (folder / "weights.q8").open("wb") as out:
        for _, shape, offset in constants:
            count = math.prod(shape)
            source.seek(offset * 4)
            if count < 4096:
                out.write(source.read(count * 4))
                continue
            for start in range(0, count, 64):
                n = min(64, count - start)
                values = struct.unpack(f"<{n}f", source.read(n * 4))
                scale = max(map(abs, values)) / 127 or 1.0
                codes = [round(value / scale) for value in values]
                out.write(struct.pack(f"<f{n}b", scale, *codes))


def prepare(destination: Path) -> None:
    with tempfile.TemporaryDirectory() as cache:
        unpack(destination, Path(cache))


def unpack(destination: Path, cache: Path) -> None:
    destination.mkdir(parents=True, exist_ok=True)
    for name, (expected, locales) in SOURCES.items():
        archive = cache / (name + ".zip")
        subprocess.run(["curl", "-fSL", "--progress-bar", "--retry", "3", f"{BASE}/hashgentic-{name}.zip",
                        "-o", str(archive)], check=True)
        digest = hashlib.sha256()
        with archive.open("rb") as data:
            for block in iter(lambda: data.read(1024 * 1024), b""):
                digest.update(block)
        if digest.hexdigest() != expected:
            raise ValueError(f"Unexpected SHA-256 for {archive}")
        with zipfile.ZipFile(archive) as bundle:
            for locale in locales:
                folder = destination / locale
                folder.mkdir(exist_ok=True)
                files = ["model.json", "weights.f32", "SOURCE.md", "MODEL_CARD"]
                if locale in ("english", "en-gb"):
                    files.extend(["cmudict.dict", "CMUDICT-LICENSE"])
                for filename in files:
                    with bundle.open(f"{locale}/{filename}") as source, (folder / filename).open("wb") as output:
                        shutil.copyfileobj(source, output)
                compact(folder)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    prepare(parser.parse_args().destination)
