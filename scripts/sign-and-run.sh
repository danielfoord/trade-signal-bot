#!/bin/sh
# Cargo runs programs through this on macOS. The app is signed first, so that the keychain knows it again after a rebuild:
# "Always Allow" goes by the signature, and a build without a certificate has a new one every time.
case "$1" in
  */debug/signal-desk | */release/signal-desk)
    if [ -n "${APPLE_SIGNING_IDENTITY:-}" ]; then
      codesign --force --sign "$APPLE_SIGNING_IDENTITY" --identifier io.github.danielfoord.signaldesk "$1" ||
        echo "Couldn't sign the app: macOS will ask for the keychain again." >&2
    fi
    ;;
esac
exec "$@"
