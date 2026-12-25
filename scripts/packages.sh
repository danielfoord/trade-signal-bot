# Sourced by the devbox init hook and by the devbox scripts that need npm's packages.
#
# Installs them when package-lock.json isn't the one they were last installed from, as after a pull.
if ! cmp -s "$DEVBOX_PROJECT_ROOT/package-lock.json" "$DEVBOX_PROJECT_ROOT/node_modules/.installed-lock.json"; then
  (cd "$DEVBOX_PROJECT_ROOT" && npm install --no-audit --no-fund && cp package-lock.json node_modules/.installed-lock.json)
fi
