#!/bin/sh
# Installs the latest HashGentic for this Linux or macOS machine into
# ~/.local/bin (or $HASHGENTIC_INSTALL_DIR), after checking its checksum.
#
#   curl -fsSL https://raw.githubusercontent.com/Hash-7777/HashGentic-CLI/main/scripts/install.sh | sh
set -eu

repo="Hash-7777/HashGentic-CLI"
dir="${HASHGENTIC_INSTALL_DIR:-$HOME/.local/bin}"

case "$(uname -s)" in
  Linux) os=linux ;;
  Darwin) os=macos ;;
  *) echo "This installer is for Linux and macOS. On Windows use scripts/install.ps1." >&2; exit 1 ;;
esac
case "$(uname -m)" in
  x86_64|amd64) arch=x86_64 ;;
  arm64|aarch64) arch=arm64 ;;
  *) echo "No build for $(uname -m) yet. Build from source: cargo install --git https://github.com/$repo" >&2; exit 1 ;;
esac

tag=$(curl -fsSL "https://api.github.com/repos/$repo/releases" | grep -m1 '"tag_name"' | cut -d'"' -f4)
[ -n "$tag" ] || { echo "No release found." >&2; exit 1; }
name="hashgentic-$tag-$os-$arch"
base="https://github.com/$repo/releases/download/$tag"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

echo "Downloading HashGentic $tag for $os $arch"
curl -fsSL "$base/$name.tar.gz" -o "$tmp/$name.tar.gz"
curl -fsSL "$base/$name.tar.gz.sha256" -o "$tmp/$name.tar.gz.sha256"
(cd "$tmp" && if command -v sha256sum >/dev/null; then sha256sum -c "$name.tar.gz.sha256"; else shasum -a 256 -c "$name.tar.gz.sha256"; fi) >/dev/null \
  || { echo "The checksum does not match. Nothing was installed." >&2; exit 1; }
tar xzf "$tmp/$name.tar.gz" -C "$tmp"
mkdir -p "$dir"
mv "$tmp/$name/hashgentic" "$dir/hashgentic"
chmod +x "$dir/hashgentic"
# Downloads on macOS are marked as from the internet; the checksum above was checked.
[ "$os" = macos ] && xattr -d com.apple.quarantine "$dir/hashgentic" 2>/dev/null || true

echo "Installed to $dir/hashgentic"
case ":$PATH:" in
  *":$dir:"*) echo "Type hashgentic in any project folder." ;;
  *) echo "Add $dir to your PATH, then type hashgentic in any project folder." ;;
esac
