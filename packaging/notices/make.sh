#!/usr/bin/env bash
# Writes the licence notices of everything that the program for TARGET contains.
# Usage: packaging/notices/make.sh TARGET FOLDER
# Needs cargo-about 0.9.3 and the network.
set -euo pipefail
TARGET="$1"
FOLDER="$2"
HERE="$(cd "$(dirname "$0")" && pwd)"
NOTICES="$FOLDER/THIRD-PARTY-LICENCES.txt"

mkdir -p "$FOLDER"
if ! cargo about generate --locked --fail --target "$TARGET" --config "$HERE/about.toml" \
  --manifest-path "$HERE/../../crates/deepwash/Cargo.toml" --output-file "$NOTICES" "$HERE/about.hbs" \
  2> "$FOLDER/messages.txt" || grep --quiet -E 'WARN|ERROR' "$FOLDER/messages.txt"; then
  cat "$FOLDER/messages.txt" >&2
  echo "A licence could not be read. Correct packaging/notices/about.toml." >&2
  exit 1
fi
rm "$FOLDER/messages.txt"
if grep -nE '<(owner|copyright holders?)>|<year> <|\[(year|fullname)\]' "$NOTICES"; then
  echo "A library has no licence text of its own. Name its file in packaging/notices/about.toml." >&2
  exit 1
fi
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "$FOLDER/RUST-LICENCES.html"
test -s "$FOLDER/RUST-LICENCES.html"
if [[ "$TARGET" == *-musl ]] && ! grep --quiet 'musl libc' "$FOLDER/RUST-LICENCES.html"; then
  echo "The notices of Rust no longer name musl libc, which this program contains." >&2
  exit 1
fi
