#!/bin/sh
# Installs the latest HashGentic for this Linux or macOS machine, after
# checking its checksum, into a folder already on your PATH when there is one
# you can write to (or $HASHGENTIC_INSTALL_DIR). Otherwise it uses
# ~/.local/bin and adds that to your shell's start-up file.
#
#   curl -fsSL https://raw.githubusercontent.com/Hash-7777/HashGentic-CLI/main/scripts/install.sh | sh
set -eu

repo="Hash-7777/HashGentic-CLI"
on_path() { case ":$PATH:" in *":$1:"*) return 0 ;; esac; return 1; }
dir="${HASHGENTIC_INSTALL_DIR:-}"
if [ -z "$dir" ]; then
  for d in "$HOME/.local/bin" "$HOME/bin" /opt/homebrew/bin /usr/local/bin; do
    if on_path "$d" && [ -d "$d" ] && [ -w "$d" ]; then dir="$d"; break; fi
  done
fi
dir="${dir:-$HOME/.local/bin}"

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

# The latest full release: the release page's redirect names it, with no
# request limit; GitHub's API, read whole, is the fallback.
tag=$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/$repo/releases/latest" 2>/dev/null \
  | sed -n 's#.*/releases/tag/##p')
if [ -z "$tag" ]; then
  meta=$(curl -fsSL "https://api.github.com/repos/$repo/releases/latest" || true)
  tag=$(printf '%s\n' "$meta" | grep -m1 '"tag_name"' | cut -d'"' -f4)
fi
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
if on_path "$dir"; then
  echo "Done. Open a project folder and type: hashgentic"
else
  case "${SHELL:-}" in
    */zsh) rc="$HOME/.zshrc" ;;
    */bash) [ "$os" = macos ] && rc="$HOME/.bash_profile" || rc="$HOME/.bashrc" ;;
    *) rc="$HOME/.profile" ;;
  esac
  line="export PATH=\"$dir:\$PATH\""
  grep -qsF "$line" "$rc" || printf '\n# HashGentic\n%s\n' "$line" >> "$rc"
  echo "Added $dir to your PATH in $rc."
  echo "Done. Open a new terminal, go to a project folder and type: hashgentic"
fi
