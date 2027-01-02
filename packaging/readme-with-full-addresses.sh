#!/usr/bin/env bash
set -euo pipefail
TAG="${1:?usage: packaging/readme-with-full-addresses.sh TAG}"
PICTURES="https://raw.githubusercontent.com/SoluceTechnologies/deepwash/$TAG"
PAGES="https://github.com/SoluceTechnologies/deepwash/blob/$TAG"

sed -E \
  -e "s#(!\[[^]]*\]\()([A-Za-z][^):]*\))#\1$PICTURES/\2#g" \
  -e "s#(\]\()([A-Za-z][^):]*\))#\1$PAGES/\2#g" \
  "$(dirname "$0")/../README.md"
