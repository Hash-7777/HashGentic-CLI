#!/usr/bin/env bash
#
# Fails when a tracked or staged file names another product.
#
# The list of names is kept outside the repository, in .git/info/barred-names
# (one name per line), so the list itself is never committed. With no list
# present the check says so and passes: a fresh clone has nothing to compare.
#
# Usage: scripts/check-names.sh            every tracked file
#        scripts/check-names.sh --staged   only lines being added in this commit
set -uo pipefail

root="$(git rev-parse --show-toplevel)"
list="$(git rev-parse --git-dir)/info/barred-names"
if [ ! -s "$list" ]; then
  echo "check-names: no barred-name list at $list, nothing to check." >&2
  exit 0
fi

pattern="$(grep -v '^[[:space:]]*$' "$list" | sed 's/[.[\*^$()+?{|]/\\&/g' | paste -sd'|' -)"
[ -z "$pattern" ] && exit 0

if [ "${1:-}" = "--staged" ]; then
  hits="$(git diff --cached --diff-filter=ACM -U0 | grep '^+' | grep -v '^+++' | grep -nE "\b($pattern)\b" || true)"
else
  hits="$(cd "$root" && git ls-files -z | xargs -0 grep -InE "\b($pattern)\b" 2>/dev/null || true)"
fi

if [ -n "$hits" ]; then
  echo "These lines name another product. Describe the kind of thing instead:" >&2
  printf '%s\n' "$hits" | sed 's/^/  /' | head -40 >&2
  exit 1
fi
exit 0
