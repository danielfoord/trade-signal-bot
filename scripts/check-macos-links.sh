#!/bin/sh
# Fails if the release binary links anything outside the system (e.g. /nix/store),
# which would make the bundled .app crash on other Macs.
[ "$(uname)" = Darwin ] || exit 0
bin="${1:-src-tauri/target/release/bundle/macos/Signal Desk.app/Contents/MacOS/Signal Desk}"
# Libraries are indented; the other lines name the file, once per architecture.
libs="$(otool -L "$bin" | grep '^[[:space:]]')" || { echo "error: can't read $bin" >&2; exit 1; }
bad="$(echo "$libs" | grep -v -e '^[[:space:]]*/System/Library/' -e '^[[:space:]]*/usr/lib/')"
if [ -n "$bad" ]; then
  echo "error: $bin links non-system libraries:" >&2
  echo "$bad" >&2
  exit 1
fi
echo "ok: $bin links only system libraries"
