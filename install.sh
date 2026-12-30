#!/bin/sh
# Installs Diktor into /Applications:
#   curl -fsSL https://raw.githubusercontent.com/chikiday/diktor/main/install.sh | sh
# Uninstall (settings, history and languages are kept):
#   curl -fsSL https://raw.githubusercontent.com/chikiday/diktor/main/install.sh | sh -s -- --uninstall
set -eu

# Everything is inside a function so that a partially downloaded script does nothing.
main() {
  url="${DIKTOR_URL:-https://github.com/chikiday/diktor/releases/latest/download}"
  dir="${DIKTOR_DIR:-/Applications}"
  app="$dir/Diktor.app"
  archive="Diktor-macos-arm64.zip"

  if [ "${1:-}" = "--uninstall" ]; then
    quit
    rm -rf "$app"
    echo "Diktor is removed. Settings and history are still in ~/Library/Application Support/app.diktor.desktop"
    return
  fi

  [ "$(uname -s)" = "Darwin" ] || fail "Diktor works on macOS only."
  # under Rosetta uname says x86_64 even on Apple Silicon
  [ "$(sysctl -n hw.optional.arm64 2>/dev/null || echo 0)" = "1" ] || fail "This build needs a Mac with Apple Silicon. On Intel, build from source: https://github.com/chikiday/diktor"
  [ "$(sw_vers -productVersion | cut -d. -f1)" -ge 13 ] || fail "Diktor needs macOS 13 or later."
  [ -w "$dir" ] || fail "No permission to write to $dir. Run this from an administrator account."

  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  echo "Downloading Diktor…"
  curl -fL --progress-bar -o "$tmp/$archive" "$url/$archive" || fail "Download failed. Check your connection and try again."
  curl -fsSL -o "$tmp/$archive.sha256" "$url/$archive.sha256" || fail "Download failed. Check your connection and try again."
  (cd "$tmp" && shasum -a 256 -c "$archive.sha256" >/dev/null 2>&1) || fail "The downloaded file is damaged. Try again."
  ditto -x -k "$tmp/$archive" "$tmp/app"
  codesign --verify --deep --strict "$tmp/app/Diktor.app" 2>/dev/null || fail "The app signature is broken. Try again."

  quit
  # the old version is removed only once the new one is ready to take its place
  rm -rf "$app"
  mv "$tmp/app/Diktor.app" "$app"
  echo "Installed: $app"
  [ -n "${DIKTOR_NO_OPEN:-}" ] || open "$app"
  echo "Allow Microphone and Accessibility in the window that opens, then press right ⌥ and speak."
}

quit() {
  [ -d "$app" ] || return 0
  pkill -f "^$app/Contents/MacOS/" 2>/dev/null || return 0
  sleep 1
}

fail() {
  echo "$1" >&2
  exit 1
}

main "$@"
