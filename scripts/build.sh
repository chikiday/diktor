#!/bin/sh
# Собирает Diktor.app. Имя сертификата берётся из .signing.env (в git не попадает):
#   APPLE_SIGNING_IDENTITY="Имя сертификата"
# Без него подпись разовая, и macOS забывает разрешения после каждой сборки.
set -e
cd "$(dirname "$0")/.."
if [ -f .signing.env ]; then
  set -a
  . ./.signing.env
  set +a
fi
# иначе в приложение попадут пути вида /Users/имя/.cargo/…
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/build"
exec pnpm tauri build "$@"
