# Sourced by the devbox init hook and by every devbox script.
#
# macOS: compile and link with Xcode's toolchain and SDK, not the Nix stdenv one,
# otherwise binaries link /nix/store/.../libiconv and the bundled .app won't run on
# other Macs, and bundle_dmg.sh can't find SetFile (DEVELOPER_DIR points at the Nix SDK).
#
# The scripts source this too because devbox skips the init hook when `devbox run`
# is nested inside a devbox shell, yet still re-applies the Nix environment.
if [ "$(uname)" = Darwin ]; then
  unset DEVELOPER_DIR MACOSX_DEPLOYMENT_TARGET
  export SDKROOT="$(/usr/bin/xcrun --sdk macosx --show-sdk-path)" \
    CC=/usr/bin/clang CXX=/usr/bin/clang++ \
    CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER=/usr/bin/clang \
    CARGO_TARGET_X86_64_APPLE_DARWIN_LINKER=/usr/bin/clang

  # Sign with the developer's own certificate, if there is one, or macOS asks for the keychain after every build.
  # Tauri reads the same variable for the bundle. Without a certificate the build is signed ad hoc, as in CI.
  if [ -z "${APPLE_SIGNING_IDENTITY:-}" ]; then
    APPLE_SIGNING_IDENTITY="$(/usr/bin/security find-identity -v -p codesigning | awk '/Developer ID Application|Apple Development/ { print $2; exit }')"
    if [ -n "$APPLE_SIGNING_IDENTITY" ]; then export APPLE_SIGNING_IDENTITY; else unset APPLE_SIGNING_IDENTITY; fi
  fi
  signer="${DEVBOX_PROJECT_ROOT:-$(git rev-parse --show-toplevel)}/scripts/sign-and-run.sh"
  export CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER="$signer" CARGO_TARGET_X86_64_APPLE_DARWIN_RUNNER="$signer"
  unset signer
fi
