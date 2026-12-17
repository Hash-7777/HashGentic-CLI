#!/usr/bin/env python3
"""Make one release archive per OS from the workflow's architecture artifacts."""
import argparse
from pathlib import Path
import re
import shutil
import tarfile
from tempfile import TemporaryDirectory
import zipfile


def bundle(tag: str, artifacts: Path, destination: Path) -> None:
    if not re.fullmatch(r"v[0-9][a-zA-Z0-9.+-]*", tag):
        raise ValueError(f"Invalid release tag: {tag}")
    destination.mkdir(parents=True, exist_ok=True)
    builds = {
        "linux": ("x86_64", "arm64"),
        "macos": ("x86_64", "arm64"),
        "windows": ("x86_64",),
    }
    with TemporaryDirectory() as temp:
        staging = Path(temp)
        for system, architectures in builds.items():
            package = staging / f"hashgentic-{tag}-{system}"
            package.mkdir()
            for document in ("README.md", "LICENSE"):
                shutil.copyfile(document, package / document)
            binary = "hashgentic.exe" if system == "windows" else "hashgentic"
            for arch in architectures:
                folder = package if system == "windows" else package / arch
                folder.mkdir(exist_ok=True)
                target = folder / binary
                shutil.copyfile(artifacts / f"{system}-{arch}" / binary, target)
                target.chmod(0o755)
            if system == "windows":
                with zipfile.ZipFile(
                    destination / f"{package.name}.zip", "w", zipfile.ZIP_DEFLATED
                ) as archive:
                    for file in sorted(package.iterdir()):
                        archive.write(file, file.relative_to(staging))
            else:
                with tarfile.open(destination / f"{package.name}.tar.gz", "w:gz") as archive:
                    archive.add(package, arcname=package.name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag")
    parser.add_argument("artifacts", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    bundle(args.tag, args.artifacts, args.destination)
