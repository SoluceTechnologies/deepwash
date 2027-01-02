#!/usr/bin/env bash
set -euo pipefail
VERSION="${1:?usage: packaging/release-notes.sh VERSION}"
PAGE="$(dirname "$0")/../docs-public/release-notes/$VERSION.md"
if [ -s "$PAGE" ]; then
  cat "$PAGE"
  exit
fi
LAST=$(git describe --tags --abbrev=0 --exclude "$VERSION")
git log --no-merges --format='- %s' "$LAST..HEAD" --extended-regexp --grep='^(feat|fix|perf)[(!:]'
