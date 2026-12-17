"""Verify pinned HashGentic data at build time. The product never fetches voices."""
import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess
import zipfile

SOURCES = {
    "english-voice-pack": ("7811f20fcfb1162bb55eec7ea04337651f52402987bc2424d8c32106a1ad448b", ["english"]),
    "additional-voice-packs": ("2d2f2a7b5fe753659e421b46c950c30aa50d4f173c4944b1aaa5187a2c9ba5f9", ["en-gb", "es-es", "it-it"]),
}
BASE = "https://github.com/Hash-7777/HashGentic-CLI/releases/download/v1.2.0"


def prepare(destination: Path) -> None:
    destination.mkdir(parents=True, exist_ok=True)
    for name, (expected, locales) in SOURCES.items():
        archive = destination / (name + ".zip")
        if not archive.exists():
            part = archive.with_suffix(".part")
            subprocess.run(["curl", "-fsSL", "--retry", "3", f"{BASE}/hashgentic-{name}.zip",
                            "-o", str(part)], check=True)
        else:
            part = archive
        digest = hashlib.sha256()
        with part.open("rb") as data:
            for block in iter(lambda: data.read(1024 * 1024), b""):
                digest.update(block)
        if digest.hexdigest() != expected:
            raise ValueError(f"Unexpected SHA-256 for {part}")
        if part != archive:
            part.replace(archive)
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


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    prepare(parser.parse_args().destination)
