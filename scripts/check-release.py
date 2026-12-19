"""Check release artwork and README claims. Refresh only the marked download table."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import tomllib
import xml.etree.ElementTree as ET


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def check_art(version, notes):
    folder = Path("docs/assets/release") / version
    pattern = rf"https://raw\.githubusercontent\.com/Hash-7777/HashGentic-CLI/([0-9a-f]{{40}})/{re.escape(folder.as_posix())}/([\w.-]+\.svg)"
    images = re.findall(r'<img src="([^"]+)"', notes)
    files = []
    for url in dict.fromkeys(images):
        match = re.fullmatch(pattern, url)
        require(match, f"Pin the release SVG to its artwork commit: {url}")
        commit, name = match.groups()
        path = folder / name
        require(path.is_file(), f"Missing {path}")
        require(ET.parse(path).getroot().tag == "{http://www.w3.org/2000/svg}svg", f"Invalid SVG: {path}")
        pinned = subprocess.check_output(["git", "show", f"{commit}:{path.as_posix()}"])
        require(pinned == path.read_bytes().replace(b"\r\n", b"\n"), f"Update the artwork commit for {path}")
        files.append(name)
    require(files[:2] == ["banner.svg", "stats.svg"], "Start the notes with the release banner and stats strip.")
    require("divider.svg" in files and any(f.startswith("mark-") for f in files), "Add the divider and section marks.")
    require(version in (folder / "banner.svg").read_text(encoding="utf-8"), "The banner must identify this version.")


def downloads(version, notes):
    tag = f"v{version}"
    release = json.loads(subprocess.check_output(
        ["gh", "release", "view", tag, "--json", "tagName,isDraft,body,assets"]
    ))
    require(release["tagName"] == tag and not release["isDraft"], "Check the published release tag.")
    require(release["body"].replace("\r\n", "\n").strip() == notes.strip(), "Public notes differ from the release file.")
    assets = {asset["name"]: asset for asset in release["assets"]}
    rows = [f"| System | Processor | {version} archive | Size |", "| --- | --- | --- | ---: |"]
    for system, chip, suffix in [
        ("Windows", "x86-64", "windows.zip"),
        ("macOS", "Apple silicon", "macos-arm64.tar.gz"),
        ("macOS", "Intel", "macos-x86_64.tar.gz"),
        ("Linux", "x86-64", "linux-x86_64.tar.gz"),
        ("Linux", "ARM64", "linux-arm64.tar.gz"),
    ]:
        name = f"hashgentic-{tag}-{suffix}"
        asset = assets.pop(name, None)
        require(asset and asset["size"] > 0, f"Missing release archive: {name}")
        url = f"https://github.com/Hash-7777/HashGentic-CLI/releases/download/{tag}/{name}"
        require(asset["url"] == url, f"Unexpected URL for {name}")
        label = "ZIP" if name.endswith(".zip") else "TAR.GZ"
        rows.append(f"| {system} | {chip} | [{label}]({url}) | {asset['size'] / 1_000_000:.2f} MB |")
    require(not any(n.endswith((".tar.gz", ".zip")) for n in assets), "Update the list of supported archives.")
    return "\n".join(rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--published", action="store_true", help="Check live notes and README download sizes.")
    mode.add_argument("--refresh-readme", action="store_true", help="Update the table from published assets.")
    args = parser.parse_args()
    version = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
    require(args.tag == f"v{version}", "The tag must match the package version.")
    notes_file = Path(f"docs/release-notes/{args.tag}.md")
    notes = notes_file.read_text(encoding="utf-8")
    check_art(version, notes)
    for term in ("scripts/install.sh", "scripts/install.ps1", "unsigned", "unnotarized", "SHA-256"):
        require(term in notes, f"Check the installation and signing instructions for {term}.")

    path = Path("README.md")
    readme = path.read_text(encoding="utf-8")
    start, end = "<!-- release-downloads -->", "<!-- /release-downloads -->"
    require(readme.count(start) == readme.count(end) == 1 and readme.index(start) < readme.index(end),
            "Keep one marked README download table.")
    if args.published or args.refresh_readme:
        table = downloads(version, notes)
        updated = readme.split(start)[0] + start + "\n" + table + "\n" + end + readme.split(end)[1]
        require(args.refresh_readme or updated == readme, "Refresh the README with --refresh-readme.")
        readme = updated
    require(notes_file.as_posix() in readme, "Link the README to the current release notes.")
    for doc in [path, Path("docs/assets/hero.svg"), Path("docs/README.md")]:
        text = readme if doc == path else doc.read_text(encoding="utf-8")
        versions = set(re.findall(r"(?<![\d.])\d+\.\d+\.\d+(?:-(?:rc|alpha|beta)[.\d]*)?", text))
        require(versions == {version}, f"Check the release versions in {doc}: {sorted(versions)}")
    if args.refresh_readme:
        path.write_text(readme, encoding="utf-8")
    print(f"Release notes, artwork and README checked for {args.tag}.")


if __name__ == "__main__":
    main()
