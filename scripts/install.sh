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

# Shared CI runners can exhaust the public metadata quota. Keep the
# optional credential off the command line and away from asset redirects.
release_metadata() {
  if [ -n "${HASHGENTIC_CI_TOKEN:-}" ]; then
    printf 'Authorization: Bearer %s\n' "$HASHGENTIC_CI_TOKEN" | curl -fsS -H @- "https://api.github.com/repos/$repo/releases/$1"
  else
    curl -fsSL "https://api.github.com/repos/$repo/releases/$1"
  fi
}
meta=""
tag=$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/$repo/releases/latest" 2>/dev/null \
  | sed -n 's#.*/releases/tag/##p')
if [ -z "$tag" ]; then
  meta=$(release_metadata latest || true)
  tag=$(printf '%s\n' "$meta" | grep -m1 '"tag_name"' | cut -d'"' -f4)
fi
[ -n "$tag" ] || { echo "No release found." >&2; exit 1; }
base="https://github.com/$repo/releases/download/$tag"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

echo "Downloading HashGentic $tag for $os $arch"
name="hashgentic-$tag-$os"
archive="$name.tar.gz"
status=$(curl -sSL -o "$tmp/$archive" -w '%{http_code}' "$base/$archive")
case "$status" in
  200)
    # The asset digest is part of the published release metadata.
    if [ -z "$meta" ]; then
      meta=$(release_metadata "tags/$tag")
    fi
    want=$(printf '%s\n' "$meta" | awk -F '"' -v asset="$archive" '
      /^[[:space:]]*"name"[[:space:]]*:/ {
        match_name = ($4 == asset)
      }
      match_name && /^[[:space:]]*"digest"[[:space:]]*:/ {
        if ($4 ~ /^sha256:/) print substr($4, 8)
        exit
      }
    ')
    binary="$tmp/$name/$arch/hashgentic"
    ;;
  404)
    # Older releases published each architecture with its own checksum.
    name="$name-$arch"
    archive="$name.tar.gz"
    curl -fsSL "$base/$archive" -o "$tmp/$archive"
    curl -fsSL "$base/$archive.sha256" -o "$tmp/$archive.sha256"
    want=$(awk 'NR == 1 { print $1 }' "$tmp/$archive.sha256")
    binary="$tmp/$name/hashgentic"
    ;;
  *)
    echo "Could not download the archive (HTTP $status)." >&2
    exit 1
    ;;
esac

if command -v sha256sum >/dev/null; then
  have=$(sha256sum "$tmp/$archive")
else
  have=$(shasum -a 256 "$tmp/$archive")
fi
[ "${#want}" -eq 64 ] && [ "$want" = "${have%% *}" ] ||
  { echo "The archive could not be verified. Nothing was installed." >&2; exit 1; }
tar xzf "$tmp/$archive" -C "$tmp"
mkdir -p "$dir"
mv "$binary" "$dir/hashgentic"
chmod +x "$dir/hashgentic"
# Downloads on macOS are marked as from the internet; the checksum above was checked.
[ "$os" = macos ] && xattr -d com.apple.quarantine "$dir/hashgentic" 2>/dev/null || true

echo "Installed to $dir/hashgentic"
if on_path "$dir"; then
  echo "Done. Type hashgentic to open on the Desktop, or hashgentic -C to choose a project."
else
  case "${SHELL:-}" in
    */zsh) rc="$HOME/.zshrc" ;;
    */bash) [ "$os" = macos ] && rc="$HOME/.bash_profile" || rc="$HOME/.bashrc" ;;
    *) rc="$HOME/.profile" ;;
  esac
  line="export PATH=\"$dir:\$PATH\""
  grep -qsF "$line" "$rc" || printf '\n# HashGentic\n%s\n' "$line" >> "$rc"
  echo "Added $dir to your PATH in $rc."
  echo "Done. Open a new terminal and type: hashgentic"
fi
