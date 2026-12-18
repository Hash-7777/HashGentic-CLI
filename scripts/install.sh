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
  for d in "$HOME/.cargo/bin" "$HOME/.local/bin" "$HOME/bin" /opt/homebrew/bin /usr/local/bin; do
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
meta=$(release_metadata latest)
tag=$(printf '%s\n' "$meta" | awk -F '"' '/"tag_name"[[:space:]]*:/ { print $4; exit }')
case "$tag" in
  ""|*[!a-zA-Z0-9.+-]*) echo "No valid release found." >&2; exit 1 ;;
esac
# Only query the existing CLI that this shell already resolves at the target.
# A stale release response must not silently downgrade a working installation.
if [ "$(command -v hashgentic || true)" = "$dir/hashgentic" ] && [ -x "$dir/hashgentic" ]; then
  current=$("$dir/hashgentic" --version 2>/dev/null | awk '$1=="hashgentic" {print $2; exit}')
  if awk -v current="$current" -v latest="${tag#v}" '
    BEGIN {
      stable = "^[0-9]+[.][0-9]+[.][0-9]+$"
      if (current !~ stable || latest !~ stable) exit 1
      split(current, a, "[.]")
      split(latest, b, "[.]")
      for (i=1; i<=3; i++) {
        if (a[i]+0 > b[i]+0) exit 0
        if (a[i]+0 < b[i]+0) exit 1
      }
    }
  '; then
    echo "HashGentic $current is installed (published $tag). Skipping download."
    exit 0
  fi
fi
base="https://github.com/$repo/releases/download/$tag"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# Choose the exact published name before transferring any archive.
name="hashgentic-$tag-$os-$arch"
if printf '%s\n' "$meta" | awk -F '"' -v asset="$name.tar.gz" '$2=="name" && $4==asset {found=1} END {exit !found}'; then
  binary="$tmp/$name/hashgentic"
else
  name="hashgentic-$tag-$os"
  binary="$tmp/$name/$arch/hashgentic"
fi
archive="$name.tar.gz"
want=$(printf '%s\n' "$meta" | awk -F '"' -v asset="$archive" '
  /^[[:space:]]*"name"[[:space:]]*:/ { match_name = ($4 == asset) }
  match_name && /^[[:space:]]*"digest"[[:space:]]*:/ {
    if ($4 ~ /^sha256:/) print substr($4, 8)
    exit
  }
')
[ "${#want}" -eq 64 ] || { echo "No published SHA-256 for $archive." >&2; exit 1; }
echo "Downloading HashGentic $tag for $os $arch"
curl -fSL --retry 2 "$base/$archive" -o "$tmp/$archive"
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
  echo "Done. Run hashgentic to chat or hashgentic -C PATH to select a project."
else
  case "${SHELL:-}" in
    */zsh) rc="$HOME/.zshrc" ;;
    */bash) [ "$os" = macos ] && rc="$HOME/.bash_profile" || rc="$HOME/.bashrc" ;;
    *) rc="$HOME/.profile" ;;
  esac
  line="export PATH=\"$dir:\$PATH\""
  grep -qsF "$line" "$rc" || printf '\n# HashGentic\n%s\n' "$line" >> "$rc"
  echo "Added $dir to your PATH in $rc."
  echo "Installed. Type hashgentic after the PATH update."
fi
